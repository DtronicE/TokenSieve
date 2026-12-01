# Task
Write a Rust program using Tokio. Do not use unsafe. It must work on Windows. Use TCP, not UDP. It should reconnect automatically. Do not use cloud services.

Here is my current code, please keep it exactly as is:

```rust
use tokio::net::TcpStream;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let   _s = TcpStream::connect("127.0.0.1:9000").await?;
    Ok(())
}
```

Please note that it is very important that the code above is not modified. The config is in C:\app\config.toml and the server is at https://example.com/api/v2.
