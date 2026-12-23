use std::env;
use std::net::SocketAddr;

/// Application configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub server_host: String,
    pub server_port: u16,
}

impl Config {
    /// Loads configuration from environment variables.
    ///
    /// Reads `NEON_DATABASE_URL` (or `DATABASE_URL` as fallback),
    /// `SERVER_HOST` (default `"0.0.0.0"`), and `SERVER_PORT` (default `3000`).
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("NEON_DATABASE_URL")
            .or_else(|_| env::var("DATABASE_URL"))
            .map_err(|_| "NEON_DATABASE_URL (or DATABASE_URL) must be set".to_string())?;

        if database_url.trim().is_empty() {
            return Err("NEON_DATABASE_URL cannot be empty".to_string());
        }

        let server_host = env::var("SERVER_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let server_port = env::var("SERVER_PORT")
            .unwrap_or_else(|_| "3000".to_string())
            .parse::<u16>()
            .map_err(|e| format!("Invalid SERVER_PORT: {e}"))?;

        Ok(Self {
            database_url,
            server_host,
            server_port,
        })
    }

    /// Formats the bind address as `host:port`, validating it as a `SocketAddr`.
    pub fn socket_addr(&self) -> Result<SocketAddr, String> {
        format!("{}:{}", self.server_host, self.server_port)
            .parse()
            .map_err(|e| format!("Invalid server address: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_addr_parses_valid_host_and_port() {
        let config = Config {
            database_url: "postgres://localhost/test".to_string(),
            server_host: "127.0.0.1".to_string(),
            server_port: 8080,
        };

        let addr = config.socket_addr().expect("valid socket addr");
        assert_eq!(addr.to_string(), "127.0.0.1:8080");
    }

    #[test]
    fn socket_addr_rejects_invalid_host() {
        let config = Config {
            database_url: "postgres://localhost/test".to_string(),
            server_host: "not-an-ip".to_string(),
            server_port: 3000,
        };

        assert!(config.socket_addr().is_err());
    }
}
