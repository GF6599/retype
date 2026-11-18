pub fn greet(name: &str) -> String {
    let trimmed = name.trim();
    format!("Hello, {trimmed}!")
}
