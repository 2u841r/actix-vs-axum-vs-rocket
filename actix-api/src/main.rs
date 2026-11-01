use actix_web::{App, HttpResponse, HttpServer, Responder, delete, get, post, web};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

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

#[get("/health")]
async fn health() -> impl Responder {
    HttpResponse::Ok().body("OK")
}

#[get("/todos")]
async fn list_todos(state: web::Data<AppState>) -> impl Responder {
    let mut todos: Vec<Todo> = state.todos.lock().unwrap().values().cloned().collect();
    todos.sort_by_key(|t| t.id);
    HttpResponse::Ok().json(todos)
}

#[post("/todos")]
async fn create_todo(state: web::Data<AppState>, body: web::Json<CreateTodo>) -> impl Responder {
    let id = state.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    let todo = Todo { id, title: body.into_inner().title, completed: false };
    state.todos.lock().unwrap().insert(id, todo.clone());
    HttpResponse::Ok().json(todo)
}

#[get("/todos/{id}")]
async fn get_todo(state: web::Data<AppState>, path: web::Path<u64>) -> impl Responder {
    let todo = state.todos.lock().unwrap().get(&path.into_inner()).cloned();
    match todo {
        Some(todo) => HttpResponse::Ok().json(todo),
        None => HttpResponse::NotFound().finish(),
    }
}

#[delete("/todos/{id}")]
async fn delete_todo(state: web::Data<AppState>, path: web::Path<u64>) -> impl Responder {
    state.todos.lock().unwrap().remove(&path.into_inner());
    HttpResponse::NoContent().finish()
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    println!("actix-web listening on :3002");
    // web::Data is already an Arc; create once and clone into each worker.
    let state = web::Data::new(AppState::default());
    HttpServer::new(move || {
        App::new()
            .app_data(state.clone())
            .service(health)
            .service(list_todos)
            .service(create_todo)
            .service(get_todo)
            .service(delete_todo)
    })
    .bind(("0.0.0.0", 3002))?
    .run()
    .await
}
