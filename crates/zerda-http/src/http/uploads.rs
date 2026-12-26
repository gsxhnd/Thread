//! 文件和 multipart 正文按段发送，只在内存中保留字段、边界和文件句柄。
use std::{io, path::Path};

use bytes::Bytes;
use futures_util::{
    StreamExt, TryStreamExt,
    stream::{self, BoxStream},
};
use http::{HeaderValue, Request, header};
use http_body_util::{BodyExt, StreamBody};
use hyper::body::Frame;
use percent_encoding::{CONTROLS, utf8_percent_encode};
use tokio::{fs::File, io::AsyncReadExt};
use tokio_util::io::ReaderStream;
use zerda_model::{Body, Draft, Field};

use super::{fields, request::prepare, transport::WireBody};

#[derive(Default)]
struct Upload {
    parts: Vec<BoxStream<'static, io::Result<Bytes>>>,
    length: u64,
}

impl Upload {
    fn text(&mut self, text: String) {
        self.length += text.len() as u64;
        self.parts
            .push(stream::once(async { Ok(Bytes::from(text)) }).boxed());
    }

    async fn file(&mut self, path: &Path) -> Result<(), String> {
        // 先排除目录和管道等特殊文件，避免打开时阻塞。
        if !tokio::fs::metadata(path)
            .await
            .map_err(|e| format!("文件不可用：{e}"))?
            .is_file()
        {
            return Err("只能上传普通文件".into());
        }
        let file = File::open(path)
            .await
            .map_err(|e| format!("打开文件失败：{e}"))?;
        let size = file
            .metadata()
            .await
            .map_err(|e| format!("读取文件信息失败：{e}"))?
            .len();
        self.length = self.length.checked_add(size).ok_or("上传内容过大")?;
        self.parts.push(ReaderStream::new(file.take(size)).boxed());
        Ok(())
    }

    fn into_body(self) -> WireBody {
        let frames = stream::iter(self.parts).flatten().map_ok(Frame::data);
        StreamBody::new(frames).boxed_unsync()
    }
}

fn selected(path: Option<&Path>) -> Result<&Path, String> {
    path.ok_or_else(|| "请先选择要上传的文件，重新打开工作区后需重新选择".into())
}

// 字段名和文件名位于双引号内，不能允许换行或引号改变分段头。
fn quoted(value: &str) -> impl std::fmt::Display + '_ {
    const ESCAPE: &percent_encoding::AsciiSet = &CONTROLS.add(b'"').add(b'\\');
    utf8_percent_encode(value, ESCAPE)
}

async fn multipart(draft: &Draft, vars: &[Field], boundary: &str) -> Result<Upload, String> {
    let mut body = Upload::default();
    let prefix = format!("--{boundary}\r\nContent-Disposition: form-data; name=");
    for pair in fields(&draft.form, vars) {
        let (key, value) = pair?;
        body.text(format!("{prefix}\"{}\"\r\n\r\n{value}\r\n", quoted(key)));
    }
    for upload in &draft.uploads {
        let key = upload.key.trim();
        if key.is_empty() {
            return Err("请填写文件字段名".into());
        }
        let path = selected(upload.path.as_deref())?;
        let name = path.file_name().ok_or("文件名无效")?.to_string_lossy();
        let mime = mime_guess::from_path(path).first_or_octet_stream();
        body.text(format!(
            "{prefix}\"{}\"; filename=\"{}\"\r\nContent-Type: {mime}\r\n\r\n",
            quoted(key),
            quoted(&name)
        ));
        body.file(path).await?;
        body.text("\r\n".into());
    }
    if body.parts.is_empty() {
        return Err("请添加文件或文本字段".into());
    }
    body.text(format!("--{boundary}--\r\n"));
    Ok(body)
}

pub(super) async fn build(draft: &Draft, vars: &[Field]) -> Result<Request<WireBody>, String> {
    let mut request = prepare(draft, vars)?;
    let body = if draft.body == Body::File {
        let mut body = Upload::default();
        body.file(selected(draft.file.as_deref())?).await?;
        body
    } else {
        let boundary = format!("zerda-{:032x}", rand::random::<u128>());
        let mime = HeaderValue::from_str(&format!("multipart/form-data; boundary={boundary}"))
            .map_err(|_| "生成 multipart 边界失败")?;
        request.headers_mut().insert(header::CONTENT_TYPE, mime);
        multipart(draft, vars, &boundary).await?
    };
    request
        .headers_mut()
        .insert(header::CONTENT_LENGTH, body.length.into());
    Ok(request.map(|_| body.into_body()))
}
