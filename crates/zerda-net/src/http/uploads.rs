use super::{error, fields};
use reqwest::{Request, RequestBuilder, header, multipart};
use std::path::Path;
use zerda_core::model::{Body, Draft, Field};

async fn regular_file(path: Option<&Path>) -> Result<&Path, String> {
    let path = path.ok_or("请先选择要上传的文件，重新打开工作区后需重新选择")?;
    if !tokio::fs::metadata(path)
        .await
        .map_err(|e| format!("文件不可用：{e}"))?
        .is_file()
    {
        return Err("只能上传普通文件".into());
    }
    Ok(path)
}

pub(super) async fn build(
    req: RequestBuilder,
    d: &Draft,
    vars: &[Field],
) -> Result<Request, String> {
    if d.body == Body::File {
        let path = regular_file(d.file.as_deref()).await?;
        let file = tokio::fs::File::open(path)
            .await
            .map_err(|e| format!("打开文件失败：{e}"))?;
        let size = file
            .metadata()
            .await
            .map_err(|e| format!("读取文件信息失败：{e}"))?
            .len();
        let mut request = req
            .header(header::CONTENT_LENGTH, size)
            .body(file)
            .build()
            .map_err(error)?;
        request
            .headers_mut()
            .entry(header::CONTENT_TYPE)
            .or_insert(header::HeaderValue::from_static("application/octet-stream"));
        return Ok(request);
    }
    let mut form = multipart::Form::new();
    if d.uploads.is_empty() && !d.form.iter().any(Field::active) {
        return Err("请添加文件或文本字段".into());
    }
    for pair in fields(&d.form, vars) {
        let (key, value) = pair?;
        form = form.text(key.to_owned(), value.into_owned());
    }
    for upload in &d.uploads {
        let key = upload.key.trim();
        if key.is_empty() {
            return Err("请填写文件字段名".into());
        }
        let path = regular_file(upload.path.as_deref()).await?;
        form = form
            .file(key.to_owned(), path)
            .await
            .map_err(|e| format!("打开上传文件失败：{e}"))?;
    }
    req.multipart(form).build().map_err(error)
}
