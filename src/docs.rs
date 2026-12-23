use utoipa::OpenApi;

use crate::error::ErrorResponse;
use crate::handlers::{health, todo};
use crate::models::{CreateTodoRequest, HealthResponse, Todo, UpdateTodoRequest};

/// OpenAPI 3.1 specification for the To-Do REST API.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Rust To-Do API",
        version = "0.1.0",
        description = "Simple REST API for managing To-Do items with Axum, SQLx, and Neon PostgreSQL."
    ),
    tags(
        (name = "health", description = "Service health endpoints"),
        (name = "todos", description = "To-Do CRUD endpoints")
    ),
    paths(
        health::health_check,
        todo::list_todos,
        todo::get_todo,
        todo::create_todo,
        todo::update_todo,
        todo::delete_todo
    ),
    components(
        schemas(
            HealthResponse,
            Todo,
            CreateTodoRequest,
            UpdateTodoRequest,
            ErrorResponse
        )
    )
)]
pub struct ApiDoc;
