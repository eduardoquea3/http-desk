mod app;
mod folders;
mod http_requests;
mod models;
#[cfg(test)]
mod tests;

fn main() {
    app::run();
}
