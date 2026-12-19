use pm_store::ConnectionManager;

pub struct AppState {
    pub db: deadpool::managed::Pool<ConnectionManager>,
}
