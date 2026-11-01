use rocket::config::LogLevel;
use rocket::http::Status;
use rocket::serde::json::Json;
use rocket::{State, delete, get, post, routes};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Serialize, Deserialize)]
#[serde(crate = "rocket::serde")]
struct Todo {
    id: u64,
    title: String,
    completed: bool,
}

#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
struct CreateTodo {
    title: String,
}

#[derive(Default)]
struct AppState {
    todos: Mutex<HashMap<u64, Todo>>,
    next_id: AtomicU64,
}

#[get("/health")]
fn health() -> &'static str {
    "OK"
}

#[get("/todos")]
fn list_todos(state: &State<AppState>) -> Json<Vec<Todo>> {
    let mut todos: Vec<Todo> = state.todos.lock().unwrap().values().cloned().collect();
    todos.sort_by_key(|t| t.id);
    Json(todos)
}

#[post("/todos", data = "<body>")]
fn create_todo(state: &State<AppState>, body: Json<CreateTodo>) -> Json<Todo> {
    let id = state.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    let todo = Todo { id, title: body.into_inner().title, completed: false };
    state.todos.lock().unwrap().insert(id, todo.clone());
    Json(todo)
}

#[get("/todos/<id>")]
fn get_todo(state: &State<AppState>, id: u64) -> Option<Json<Todo>> {
    state.todos.lock().unwrap().get(&id).cloned().map(Json)
}

#[delete("/todos/<id>")]
fn delete_todo(state: &State<AppState>, id: u64) -> Status {
    state.todos.lock().unwrap().remove(&id);
    Status::NoContent
}

#[rocket::main]
#[allow(clippy::result_large_err)] // rocket::Error is Rocket's own type
async fn main() -> Result<(), rocket::Error> {
    // Logging off so Rocket isn't penalized vs axum/actix (which log nothing).
    let config = rocket::Config {
        port: 3003,
        address: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        log_level: LogLevel::Off,
        ..rocket::Config::release_default()
    };
    println!("rocket listening on :3003");
    let _rocket = rocket::custom(config)
        .manage(AppState::default())
        .mount("/", routes![health, list_todos, create_todo, get_todo, delete_todo])
        .launch()
        .await?;
    Ok(())
}
