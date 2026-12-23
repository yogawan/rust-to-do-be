use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::Utc;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use rust_to_do_be::db::AppState;
use rust_to_do_be::error::AppError;
use rust_to_do_be::models::{CreateTodoRequest, Todo, TodoListQuery, UpdateTodoRequest};
use rust_to_do_be::repositories::todo_repository::{BoxFuture, TodoRepository};
use rust_to_do_be::routes::create_router;

#[derive(Default)]
struct InMemoryTodoRepo {
    items: RwLock<HashMap<Uuid, Todo>>,
}

impl TodoRepository for InMemoryTodoRepo {
    fn list(&self, query: TodoListQuery) -> BoxFuture<'_, Result<Vec<Todo>, AppError>> {
        Box::pin(async move {
            let (limit, offset) = query.validate_pagination()?;
            let guard = self
                .items
                .read()
                .map_err(|_| AppError::Internal("lock poisoned".to_string()))?;

            let mut todos: Vec<Todo> = guard
                .values()
                .filter(|t| query.completed.is_none_or(|c| t.completed == c))
                .cloned()
                .collect();

            todos.sort_by_key(|a| std::cmp::Reverse(a.created_at));

            let start = usize::try_from(offset).unwrap_or(usize::MAX);
            let take = usize::try_from(limit).unwrap_or(50);

            Ok(todos.into_iter().skip(start).take(take).collect())
        })
    }

    fn get_by_id(&self, id: Uuid) -> BoxFuture<'_, Result<Todo, AppError>> {
        Box::pin(async move {
            let guard = self
                .items
                .read()
                .map_err(|_| AppError::Internal("lock poisoned".to_string()))?;

            guard
                .get(&id)
                .cloned()
                .ok_or_else(|| AppError::NotFound(format!("Todo {id} not found")))
        })
    }

    fn create(&self, req: CreateTodoRequest) -> BoxFuture<'_, Result<Todo, AppError>> {
        Box::pin(async move {
            let (title, description) = req.validate()?;
            let now = Utc::now();
            let todo = Todo {
                id: Uuid::new_v4(),
                title,
                description,
                completed: false,
                created_at: now,
                updated_at: now,
            };

            let mut guard = self
                .items
                .write()
                .map_err(|_| AppError::Internal("lock poisoned".to_string()))?;
            guard.insert(todo.id, todo.clone());

            Ok(todo)
        })
    }

    fn update(&self, id: Uuid, req: UpdateTodoRequest) -> BoxFuture<'_, Result<Todo, AppError>> {
        Box::pin(async move {
            req.validate()?;

            let mut guard = self
                .items
                .write()
                .map_err(|_| AppError::Internal("lock poisoned".to_string()))?;

            let existing = guard
                .get_mut(&id)
                .ok_or_else(|| AppError::NotFound(format!("Todo {id} not found")))?;

            if let Some(title) = req.title {
                existing.title = title.trim().to_string();
            }
            if let Some(description) = req.description {
                let trimmed = description.trim();
                existing.description = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                };
            }
            if let Some(completed) = req.completed {
                existing.completed = completed;
            }
            existing.updated_at = Utc::now();

            Ok(existing.clone())
        })
    }

    fn delete(&self, id: Uuid) -> BoxFuture<'_, Result<(), AppError>> {
        Box::pin(async move {
            let mut guard = self
                .items
                .write()
                .map_err(|_| AppError::Internal("lock poisoned".to_string()))?;

            guard
                .remove(&id)
                .map(|_| ())
                .ok_or_else(|| AppError::NotFound(format!("Todo {id} not found")))
        })
    }
}

fn test_app() -> Router {
    let repo = Arc::new(InMemoryTodoRepo::default());
    create_router(AppState::new(repo))
}

async fn read_json(res: axum::response::Response) -> Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn health_check_returns_ok() {
    let app = test_app();
    let res = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let body = read_json(res).await;
    assert_eq!(body["status"], "ok");
}

#[tokio::test]
async fn openapi_and_scalar_docs_are_served() {
    let app = test_app();

    let openapi_res = app
        .clone()
        .oneshot(
            Request::get("/api-docs/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(openapi_res.status(), StatusCode::OK);
    let spec = read_json(openapi_res).await;
    assert!(spec["paths"]["/api/v1/todos"].is_object());
    assert!(spec["components"]["schemas"]["Todo"].is_object());

    let scalar_res = app
        .oneshot(Request::get("/docs").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(scalar_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn crud_todo_lifecycle() {
    let app = test_app();

    // 1. Create
    let create_res = app
        .clone()
        .oneshot(
            Request::post("/api/v1/todos")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "title": "Write Rust API",
                        "description": "With Axum and Scalar"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let created = read_json(create_res).await;
    let id = created["id"].as_str().unwrap().to_string();
    assert_eq!(created["title"], "Write Rust API");
    assert_eq!(created["completed"], false);

    // 2. List
    let list_res = app
        .clone()
        .oneshot(Request::get("/api/v1/todos").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let list = read_json(list_res).await;
    assert_eq!(list.as_array().unwrap().len(), 1);

    // 3. Get by ID
    let get_res = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/todos/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_res.status(), StatusCode::OK);

    // 4. Update
    let update_res = app
        .clone()
        .oneshot(
            Request::put(format!("/api/v1/todos/{id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "title": "Write Clean Rust API",
                        "completed": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(update_res.status(), StatusCode::OK);
    let updated = read_json(update_res).await;
    assert_eq!(updated["title"], "Write Clean Rust API");
    assert_eq!(updated["completed"], true);

    // 5. Filter by completed=true
    let filtered_res = app
        .clone()
        .oneshot(
            Request::get("/api/v1/todos?completed=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(filtered_res.status(), StatusCode::OK);
    let filtered = read_json(filtered_res).await;
    assert_eq!(filtered.as_array().unwrap().len(), 1);

    // 6. Delete
    let delete_res = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/todos/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(delete_res.status(), StatusCode::NO_CONTENT);

    // 7. Confirm 404 after delete
    let missing_res = app
        .oneshot(
            Request::get(format!("/api/v1/todos/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing_res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn validation_errors_return_400() {
    let app = test_app();

    let empty_title = app
        .clone()
        .oneshot(
            Request::post("/api/v1/todos")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "title": "   " }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_title.status(), StatusCode::BAD_REQUEST);
    let body = read_json(empty_title).await;
    assert_eq!(body["code"], "VALIDATION_ERROR");

    let empty_update = app
        .clone()
        .oneshot(
            Request::put(format!("/api/v1/todos/{}", Uuid::new_v4()))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_update.status(), StatusCode::BAD_REQUEST);

    let bad_limit = app
        .oneshot(
            Request::get("/api/v1/todos?limit=500")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_limit.status(), StatusCode::BAD_REQUEST);
}
