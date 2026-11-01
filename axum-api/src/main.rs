use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Serialize, Deserialize)]
struct Todo {
    id: u64,
    title: String,
    completed: bool,
}

#[derive(Deserialize)]
struct CreateTodo {
    title: String,
}

#[derive(Default)]
struct AppState {
    todos: Mutex<HashMap<u64, Todo>>,
    next_id: AtomicU64,
}

#[tokio::main]
async fn main() {
    let state = Arc::new(AppState::default());
    let app = Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/todos", get(list_todos).post(create_todo))
        .route("/todos/{id}", get(get_todo).delete(delete_todo))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3001").await.unwrap();
    println!("axum listening on :3001");
    axum::serve(listener, app).await.unwrap();
}

async fn list_todos(State(state): State<Arc<AppState>>) -> Json<Vec<Todo>> {
    let mut todos: Vec<Todo> = state.todos.lock().unwrap().values().cloned().collect();
    todos.sort_by_key(|t| t.id);
    Json(todos)
}

async fn create_todo(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateTodo>,
) -> Json<Todo> {
    let id = state.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    let todo = Todo { id, title: body.title, completed: false };
    state.todos.lock().unwrap().insert(id, todo.clone());
    Json(todo)
}

async fn get_todo(
    State(state): State<Arc<AppState>>,
    Path(id): Path<u64>,
) -> Result<Json<Todo>, StatusCode> {
    state.todos.lock().unwrap().get(&id).cloned().map(Json).ok_or(StatusCode::NOT_FOUND)
}

async fn delete_todo(State(state): State<Arc<AppState>>, Path(id): Path<u64>) -> StatusCode {
    state.todos.lock().unwrap().remove(&id);
    StatusCode::NO_CONTENT
}
