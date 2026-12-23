use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::error::AppError;

const MAX_TITLE_LEN: usize = 255;
const MAX_DESCRIPTION_LEN: usize = 2000;
const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 100;

/// Health check response payload.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
}

/// Todo entity persisted in PostgreSQL.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema, PartialEq, Eq)]
pub struct Todo {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub completed: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Request payload for creating a new todo item.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateTodoRequest {
    /// Short title of the todo (1-255 characters).
    #[schema(example = "Buy groceries", min_length = 1, max_length = 255)]
    pub title: String,
    /// Optional detailed description (max 2000 characters).
    #[schema(example = "Milk, eggs, and bread", max_length = 2000)]
    pub description: Option<String>,
}

impl CreateTodoRequest {
    /// Validates and normalizes the create request.
    pub fn validate(&self) -> Result<(String, Option<String>), AppError> {
        let title = validate_title(&self.title)?;
        let description = validate_description(self.description.as_deref())?;
        Ok((title, description))
    }
}

/// Request payload for updating an existing todo item.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateTodoRequest {
    /// Updated title (1-255 characters).
    #[schema(example = "Buy groceries and snacks", min_length = 1, max_length = 255)]
    pub title: Option<String>,
    /// Updated description (max 2000 characters).
    #[schema(example = "Updated list", max_length = 2000)]
    pub description: Option<String>,
    /// Updated completion status.
    #[schema(example = true)]
    pub completed: Option<bool>,
}

impl UpdateTodoRequest {
    /// Validates that at least one field is present and all provided fields are valid.
    pub fn validate(&self) -> Result<(), AppError> {
        if self.title.is_none() && self.description.is_none() && self.completed.is_none() {
            return Err(AppError::Validation(
                "At least one field (title, description, or completed) must be provided"
                    .to_string(),
            ));
        }

        if let Some(title) = &self.title {
            validate_title(title)?;
        }

        if let Some(description) = &self.description {
            validate_description(Some(description))?;
        }

        Ok(())
    }
}

/// Query parameters for listing todos.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct TodoListQuery {
    /// Filter by completion status.
    pub completed: Option<bool>,
    /// Maximum number of items to return (1-100, default 50).
    #[param(minimum = 1, maximum = 100, default = 50)]
    pub limit: Option<i64>,
    /// Number of items to skip (default 0).
    #[param(minimum = 0, default = 0)]
    pub offset: Option<i64>,
}

impl TodoListQuery {
    /// Validates pagination parameters and returns `(limit, offset)`.
    pub fn validate_pagination(&self) -> Result<(i64, i64), AppError> {
        let limit = self.limit.unwrap_or(DEFAULT_LIMIT);
        if !(1..=MAX_LIMIT).contains(&limit) {
            return Err(AppError::Validation(format!(
                "limit must be between 1 and {MAX_LIMIT}"
            )));
        }

        let offset = self.offset.unwrap_or(0);
        if offset < 0 {
            return Err(AppError::Validation(
                "offset must be greater than or equal to 0".to_string(),
            ));
        }

        Ok((limit, offset))
    }
}

fn validate_title(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("title cannot be empty".to_string()));
    }
    if trimmed.chars().count() > MAX_TITLE_LEN {
        return Err(AppError::Validation(format!(
            "title cannot exceed {MAX_TITLE_LEN} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_description(raw: Option<&str>) -> Result<Option<String>, AppError> {
    match raw {
        None => Ok(None),
        Some(desc) => {
            let trimmed = desc.trim();
            if trimmed.chars().count() > MAX_DESCRIPTION_LEN {
                return Err(AppError::Validation(format!(
                    "description cannot exceed {MAX_DESCRIPTION_LEN} characters"
                )));
            }
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_request_trims_and_validates() {
        let req = CreateTodoRequest {
            title: "  Learn Rust  ".to_string(),
            description: Some("  Build Axum API  ".to_string()),
        };

        let (title, desc) = req.validate().expect("valid request");
        assert_eq!(title, "Learn Rust");
        assert_eq!(desc.as_deref(), Some("Build Axum API"));
    }

    #[test]
    fn create_request_rejects_blank_title() {
        let req = CreateTodoRequest {
            title: "   ".to_string(),
            description: None,
        };

        assert!(matches!(req.validate(), Err(AppError::Validation(_))));
    }

    #[test]
    fn create_request_rejects_overlong_title() {
        let req = CreateTodoRequest {
            title: "a".repeat(256),
            description: None,
        };

        assert!(matches!(req.validate(), Err(AppError::Validation(_))));
    }

    #[test]
    fn update_request_requires_at_least_one_field() {
        let req = UpdateTodoRequest {
            title: None,
            description: None,
            completed: None,
        };

        assert!(matches!(req.validate(), Err(AppError::Validation(_))));
    }

    #[test]
    fn pagination_validates_bounds() {
        let invalid_limit = TodoListQuery {
            completed: None,
            limit: Some(101),
            offset: None,
        };
        assert!(matches!(
            invalid_limit.validate_pagination(),
            Err(AppError::Validation(_))
        ));

        let invalid_offset = TodoListQuery {
            completed: None,
            limit: Some(10),
            offset: Some(-1),
        };
        assert!(matches!(
            invalid_offset.validate_pagination(),
            Err(AppError::Validation(_))
        ));

        let valid = TodoListQuery::default();
        assert_eq!(valid.validate_pagination().unwrap(), (50, 0));
    }
}
