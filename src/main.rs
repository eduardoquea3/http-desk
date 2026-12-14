mod app;
mod folders;
mod http_requests;
mod models;
#[cfg(test)]
mod tests;
mod theme;

fn main() {
    app::run();
}
