use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tracing::{debug, info, warn};

use crate::error::{Result, TramsError};

/// Manages a trycloudflare tunnel process.
pub struct CloudflareTunnel {
    child: Child,
    public_url: String,
}

impl CloudflareTunnel {
    /// Start a new cloudflared quick tunnel pointing to a local port.
    pub async fn start(local_port: u16) -> Result<Self> {
        let local_url = format!("http://localhost:{local_port}");

        info!("Starting cloudflared tunnel for {local_url}");

        let mut child = Command::new("cloudflared")
            .arg("tunnel")
            .arg("--url")
            .arg(&local_url)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| {
                TramsError::Tunnel(format!(
                    "Failed to start cloudflared (is it installed?): {e}"
                ))
            })?;

        // cloudflared prints the tunnel URL to stderr.
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| TramsError::Tunnel("No stderr from cloudflared".into()))?;

        let mut reader = BufReader::new(stderr).lines();

        let url = match tokio::time::timeout(std::time::Duration::from_secs(30), async {
            while let Ok(Some(line)) = reader.next_line().await {
                debug!("cloudflared: {line}");

                // Look for the trycloudflare.com URL in the output.
                if let Some(start) = line.find("https://") {
                    let url_part = &line[start..];
                    if let Some(end) = url_part.find(|c: char| c.is_whitespace()) {
                        let url = &url_part[..end];
                        if url.contains("trycloudflare.com") {
                            return Some(url.to_string());
                        }
                    } else if url_part.contains("trycloudflare.com") {
                        return Some(url_part.to_string());
                    }
                }
            }
            None
        })
        .await
        {
            Ok(Some(url)) => url,
            Ok(None) => {
                let _ = child.kill().await;
                return Err(TramsError::Tunnel(
                    "cloudflared exited without providing a tunnel URL".into(),
                ));
            }
            Err(_) => {
                let _ = child.kill().await;
                return Err(TramsError::Tunnel(
                    "Timed out waiting for cloudflared tunnel URL".into(),
                ));
            }
        };
        info!("Cloudflare tunnel active: {url}");

        // Spawn a task to keep reading stderr so the pipe doesn't block.
        tokio::spawn(async move {
            while let Ok(Some(line)) = reader.next_line().await {
                debug!("cloudflared: {line}");
            }
        });

        Ok(Self {
            child,
            public_url: url,
        })
    }

    /// Get the public HTTPS URL for this tunnel.
    pub fn public_url(&self) -> &str {
        &self.public_url
    }

    /// Get the webhook URL (public URL + /webhook path).
    pub fn webhook_url(&self) -> String {
        format!("{}/webhook", self.public_url)
    }

    /// Check if the tunnel process is still running.
    pub async fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Stop the tunnel.
    pub async fn stop(&mut self) {
        if let Err(e) = self.child.kill().await {
            warn!("Failed to kill cloudflared: {e}");
        } else {
            info!("Cloudflare tunnel stopped");
        }
    }
}

impl Drop for CloudflareTunnel {
    fn drop(&mut self) {
        // kill_on_drop is set, so this is a safety net.
        let _ = self.child.start_kill();
    }
}
