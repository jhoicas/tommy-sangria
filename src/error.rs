use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};

use crate::views;

/// El detalle interno va al registro; la persona solo ve una página amable.
#[derive(Debug)]
pub enum AppError {
    NotFound,
    Forbidden,
    TooMany,
    Internal(String),
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        Self::Internal(e.to_string())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, title, text) = match self {
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "Esta página no existe",
                "Puede que el producto ya no esté disponible. Mira lo que tenemos hoy.",
            ),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                "El formulario venció",
                "Vuelve a la página de reserva y envíalo de nuevo. Tu selección sigue guardada en este dispositivo.",
            ),
            Self::TooMany => (
                StatusCode::TOO_MANY_REQUESTS,
                "Demasiados intentos seguidos",
                "Espera un minuto y vuelve a intentarlo.",
            ),
            Self::Internal(detail) => {
                tracing::error!(detail, "error interno");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "No pudimos cargar la página",
                    "Inténtalo de nuevo en un momento.",
                )
            }
        };
        (status, views::error_page(title, text)).into_response()
    }
}
