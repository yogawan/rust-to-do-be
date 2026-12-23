use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::db::AppState;
use crate::error::{AppError, ErrorResponse};
use crate::models::{CreateTodoRequest, Todo, TodoListQuery, UpdateTodoRequest};

/// List all todos with optional filtering and pagination.
#[utoipa::path(
    get,
    path = "/api/v1/todos",
    tag = "todos",
    params(TodoListQuery),
    responses(
        (status = 200, description = "List of todos", body = Vec<Todo>),
        (status = 400, description = "Invalid query parameters", body = ErrorResponse)
    )
)]
pub async fn list_todos(
    State(state): State<AppState>,
    Query(query): Query<TodoListQuery>,
) -> Result<Json<Vec<Todo>>, AppError> {
    let todos = state.todo_repo.list(query).await?;
    Ok(Json(todos))
}

/// Get a single todo by its UUID.
#[utoipa::path(
    get,
    path = "/api/v1/todos/{id}",
    tag = "todos",
    params(("id" = Uuid, Path, description = "Todo UUID")),
    responses(
        (status = 200, description = "Todo found", body = Todo),
        (status = 404, description = "Todo not found", body = ErrorResponse)
    )
)]
pub async fn get_todo(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Todo>, AppError> {
    let todo = state.todo_repo.get_by_id(id).await?;
    Ok(Json(todo))
}

/// Create a new todo item.
#[utoipa::path(
    post,
    path = "/api/v1/todos",
    tag = "todos",
    request_body = CreateTodoRequest,
    responses(
        (status = 201, description = "Todo created", body = Todo),
        (status = 400, description = "Validation error", body = ErrorResponse)
    )
)]
pub async fn create_todo(
    State(state): State<AppState>,
    Json(payload): Json<CreateTodoRequest>,
) -> Result<(StatusCode, Json<Todo>), AppError> {
    let todo = state.todo_repo.create(payload).await?;
    Ok((StatusCode::CREATED, Json(todo)))
}

/// Update an existing todo item.
#[utoipa::path(
    put,
    path = "/api/v1/todos/{id}",
    tag = "todos",
    params(("id" = Uuid, Path, description = "Todo UUID")),
    request_body = UpdateTodoRequest,
    responses(
        (status = 200, description = "Todo updated", body = Todo),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 404, description = "Todo not found", body = ErrorResponse)
    )
)]
pub async fn update_todo(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateTodoRequest>,
) -> Result<Json<Todo>, AppError> {
    let todo = state.todo_repo.update(id, payload).await?;
    Ok(Json(todo))
}

/// Delete a todo item by its UUID.
#[utoipa::path(
    delete,
    path = "/api/v1/todos/{id}",
    tag = "todos",
    params(("id" = Uuid, Path, description = "Todo UUID")),
    responses(
        (status = 204, description = "Todo deleted"),
        (status = 404, description = "Todo not found", body = ErrorResponse)
    )
)]
pub async fn delete_todo(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    state.todo_repo.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
