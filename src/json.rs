use axum::{
    extract::{FromRequest, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub struct AppJson<T>(pub T);

impl<T> IntoResponse for AppJson<T>
where
    axum::Json<T>: IntoResponse,
{
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

#[derive(Debug)]
pub struct AppError {
    pub code: StatusCode,
    pub error: String,
    pub message: Option<String>,
}

impl AppError {
    const ERROR_STATUS_NAME: &str = "error";
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Error {
            error: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            message: Option<String>,
            status: &'static str,
        }

        (
            self.code,
            AppJson(Error {
                error: self.error,
                message: self.message,
                status: Self::ERROR_STATUS_NAME,
            }),
        )
            .into_response()
    }
}

impl From<JsonRejection> for AppError {
    fn from(err: JsonRejection) -> Self {
        AppError {
            code: StatusCode::BAD_REQUEST,
            error: format!("Error processing request: {err}"),
            message: None,
        }
    }
}

pub enum AppResult<T, E>
where
    AppError: From<E>,
{
    Ok(AppJson<T>),
    Err(E),
}

impl<T, E> From<Result<T, E>> for AppResult<T, E>
where
    AppError: From<E>,
{
    fn from(res: Result<T, E>) -> Self {
        match res {
            Ok(data) => Self::Ok(AppJson(data)),
            Err(err) => Self::Err(err),
        }
    }
}

impl<T, E> IntoResponse for AppResult<T, E>
where
    AppError: From<E>,
    AppJson<T>: IntoResponse,
{
    fn into_response(self) -> Response {
        match self {
            AppResult::Ok(data) => Result::Ok(data),
            AppResult::Err(err) => Result::<_, AppError>::Err(err.into()),
        }
        .into_response()
    }
}
