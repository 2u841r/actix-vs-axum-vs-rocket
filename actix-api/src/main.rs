use actix_web::{delete, get, post, web, App, HttpResponse, HttpServer, Responder};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const NUM_WORKERS: usize = 8;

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
    next_id: Mutex<u64>,
}

#[get("/health")]
async fn health() -> impl Responder {
    HttpResponse::Ok().body("OK")
}

#[get("/todos")]
async fn list_todos(state: web::Data<Arc<AppState>>) -> impl Responder {
    let mut todos: Vec<Todo> = state.todos.lock().unwrap().values().cloned().collect();
    todos.sort_by_key(|t| t.id);
    HttpResponse::Ok().json(todos)
}

#[post("/todos")]
async fn create_todo(state: web::Data<Arc<AppState>>, body: web::Json<CreateTodo>) -> impl Responder {
    let mut next_id = state.next_id.lock().unwrap();
    *next_id += 1;
    let todo = Todo { id: *next_id, title: body.title.clone(), completed: false };
    state.todos.lock().unwrap().insert(todo.id, todo.clone());
    HttpResponse::Ok().json(todo)
}

#[get("/todos/{id}")]
async fn get_todo(state: web::Data<Arc<AppState>>, path: web::Path<u64>) -> impl Responder {
    match state.todos.lock().unwrap().get(&path.into_inner()) {
        Some(todo) => HttpResponse::Ok().json(todo.clone()),
        None => HttpResponse::NotFound().body("not found"),
    }
}

#[delete("/todos/{id}")]
async fn delete_todo(state: web::Data<Arc<AppState>>, path: web::Path<u64>) -> impl Responder {
    state.todos.lock().unwrap().remove(&path.into_inner());
    HttpResponse::NoContent().finish()
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    println!("actix-web listening on :3002");
    let state = Arc::new(AppState::default());
    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(state.clone()))
            .service(health)
            .service(list_todos)
            .service(create_todo)
            .service(get_todo)
            .service(delete_todo)
    })
    .workers(NUM_WORKERS)
    .bind(("0.0.0.0", 3002))?
    .run()
    .await
}
