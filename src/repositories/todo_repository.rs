use std::future::Future;
use std::pin::Pin;

use chrono::Utc;
use sqlx::{PgPool, QueryBuilder};
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{CreateTodoRequest, Todo, TodoListQuery, UpdateTodoRequest};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Persistence abstraction for Todo items.
pub trait TodoRepository: Send + Sync {
    fn list(&self, query: TodoListQuery) -> BoxFuture<'_, Result<Vec<Todo>, AppError>>;
    fn get_by_id(&self, id: Uuid) -> BoxFuture<'_, Result<Todo, AppError>>;
    fn create(&self, req: CreateTodoRequest) -> BoxFuture<'_, Result<Todo, AppError>>;
    fn update(&self, id: Uuid, req: UpdateTodoRequest) -> BoxFuture<'_, Result<Todo, AppError>>;
    fn delete(&self, id: Uuid) -> BoxFuture<'_, Result<(), AppError>>;
}

/// PostgreSQL-backed implementation of [`TodoRepository`].
#[derive(Clone)]
pub struct PgTodoRepository {
    pool: PgPool,
}

impl PgTodoRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl TodoRepository for PgTodoRepository {
    fn list(&self, query: TodoListQuery) -> BoxFuture<'_, Result<Vec<Todo>, AppError>> {
        Box::pin(async move {
            let (limit, offset) = query.validate_pagination()?;

            let mut qb = QueryBuilder::new(
                "SELECT id, title, description, completed, created_at, updated_at FROM todos",
            );

            if let Some(completed) = query.completed {
                qb.push(" WHERE completed = ").push_bind(completed);
            }

            qb.push(" ORDER BY created_at DESC LIMIT ")
                .push_bind(limit)
                .push(" OFFSET ")
                .push_bind(offset);

            let todos = qb.build_query_as::<Todo>().fetch_all(&self.pool).await?;
            Ok(todos)
        })
    }

    fn get_by_id(&self, id: Uuid) -> BoxFuture<'_, Result<Todo, AppError>> {
        Box::pin(async move {
            let todo = sqlx::query_as::<_, Todo>(
                "SELECT id, title, description, completed, created_at, updated_at \
                 FROM todos WHERE id = $1",
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Todo {id} not found")))?;

            Ok(todo)
        })
    }

    fn create(&self, req: CreateTodoRequest) -> BoxFuture<'_, Result<Todo, AppError>> {
        Box::pin(async move {
            let (title, description) = req.validate()?;
            let id = Uuid::new_v4();
            let now = Utc::now();

            let todo = sqlx::query_as::<_, Todo>(
                "INSERT INTO todos (id, title, description, completed, created_at, updated_at) \
                 VALUES ($1, $2, $3, FALSE, $4, $4) \
                 RETURNING id, title, description, completed, created_at, updated_at",
            )
            .bind(id)
            .bind(title)
            .bind(description)
            .bind(now)
            .fetch_one(&self.pool)
            .await?;

            Ok(todo)
        })
    }

    fn update(&self, id: Uuid, req: UpdateTodoRequest) -> BoxFuture<'_, Result<Todo, AppError>> {
        Box::pin(async move {
            req.validate()?;

            let existing = self.get_by_id(id).await?;
            let title = match req.title {
                Some(t) => t.trim().to_string(),
                None => existing.title,
            };
            let description = match req.description {
                Some(d) => {
                    let trimmed = d.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                }
                None => existing.description,
            };
            let completed = req.completed.unwrap_or(existing.completed);
            let now = Utc::now();

            let updated = sqlx::query_as::<_, Todo>(
                "UPDATE todos \
                 SET title = $1, description = $2, completed = $3, updated_at = $4 \
                 WHERE id = $5 \
                 RETURNING id, title, description, completed, created_at, updated_at",
            )
            .bind(title)
            .bind(description)
            .bind(completed)
            .bind(now)
            .bind(id)
            .fetch_one(&self.pool)
            .await?;

            Ok(updated)
        })
    }

    fn delete(&self, id: Uuid) -> BoxFuture<'_, Result<(), AppError>> {
        Box::pin(async move {
            let result = sqlx::query("DELETE FROM todos WHERE id = $1")
                .bind(id)
                .execute(&self.pool)
                .await?;

            if result.rows_affected() == 0 {
                return Err(AppError::NotFound(format!("Todo {id} not found")));
            }

            Ok(())
        })
    }
}
