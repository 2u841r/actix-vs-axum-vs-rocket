use rocket::serde::json::Json;
use rocket::{delete, get, post, routes, State};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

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
    next_id: Mutex<u64>,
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
    let mut next_id = state.next_id.lock().unwrap();
    *next_id += 1;
    let todo = Todo { id: *next_id, title: body.title.clone(), completed: false };
    state.todos.lock().unwrap().insert(todo.id, todo.clone());
    Json(todo)
}

#[get("/todos/<id>")]
fn get_todo(state: &State<AppState>, id: u64) -> Option<Json<Todo>> {
    state.todos.lock().unwrap().get(&id).cloned().map(Json)
}

#[delete("/todos/<id>")]
fn delete_todo(state: &State<AppState>, id: u64) {
    state.todos.lock().unwrap().remove(&id);
}

#[rocket::main]
async fn main() -> Result<(), rocket::Error> {
    let config = rocket::Config {
        port: 3003,
        address: std::net::IpAddr::V4(std::net::Ipv4Addr::new(0, 0, 0, 0)),
        ..rocket::Config::debug_default()
    };
    println!("rocket listening on :3003");
    let _rocket = rocket::custom(config)
        .manage(AppState::default())
        .mount("/", routes![health, list_todos, create_todo, get_todo, delete_todo])
        .launch()
        .await?;
    Ok(())
}
