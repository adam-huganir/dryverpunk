//! Non-blocking, rate-limited UDP sender for telemetry export.

use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::num::NonZeroU16;
use std::time::Instant;

use dryverpunk_logic::time::Pacer;

use super::{Protocol, Sample, encode, forza};

/// Parses a user-entered UDP target: `IP:port` (IPv6 as `[::1]:port`), a bare IP or
/// `localhost` (on [`forza::DEFAULT_PORT`]), `:port` (on `127.0.0.1`), or empty
/// (`127.0.0.1:5300`). No DNS lookup.
pub fn parse_target(text: &str) -> Result<SocketAddr, String> {
    let text = text.trim();
    if let Ok(addr) = text.parse::<SocketAddr>() {
        return match addr.port() {
            0 => Err("port must be 1-65535".into()),
            _ => Ok(addr),
        };
    }
    if let Ok(ip) = text.parse::<IpAddr>() {
        return Ok((ip, forza::DEFAULT_PORT).into());
    }
    let (host, port) = match text.rsplit_once(':') {
        Some((host, port)) => {
            let port: NonZeroU16 = port
                .parse()
                .map_err(|_| format!("invalid port \"{port}\" (1-65535)"))?;
            (host, port.get())
        }
        None => (text, forza::DEFAULT_PORT),
    };
    if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        Ok((Ipv4Addr::LOCALHOST, port).into())
    } else {
        Err(format!("invalid IP address \"{host}\""))
    }
}

/// Target and cadence for [`Exporter::send`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub protocol: Protocol,
    pub target: SocketAddr,
    /// Maximum packets per second (clamped to `1..=240`).
    pub rate_hz: u16,
}

/// Runtime counters and last error for status display and logging.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub protocol: Protocol,
    pub target: Option<SocketAddr>,
    pub packets_sent: u64,
    pub send_errors: u64,
    pub last_error: Option<String>,
}

/// Owns the non-blocking UDP socket, reusable encode buffer and rate-limit clock.
pub struct Exporter {
    socket: Option<UdpSocket>,
    buf: Vec<u8>,
    pacer: Pacer,
    started_at: Instant,
    stats: Stats,
}

impl Default for Exporter {
    fn default() -> Self {
        Self::new()
    }
}

impl Exporter {
    pub fn new() -> Self {
        Self {
            socket: None,
            buf: Vec::with_capacity(512),
            pacer: Pacer::default(),
            started_at: Instant::now(),
            stats: Stats::default(),
        }
    }

    /// Monotonic milliseconds since the exporter was created, for [`Sample::timestamp_ms`].
    pub fn timestamp_ms(&self, now: Instant) -> u32 {
        now.saturating_duration_since(self.started_at).as_millis() as u32
    }

    /// Close the socket and reset rate-limit state (called when disabled or on plugin unload).
    pub fn reset(&mut self) {
        self.socket = None;
        self.pacer.reset();
        self.stats.protocol = Protocol::Off;
        self.stats.target = None;
        self.stats.last_error = None;
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    /// Encode and send `sample` over UDP if `config.protocol` is enabled and the rate-limit
    /// interval has elapsed. Never blocks the caller; returns `true` when a datagram was handed
    /// to the OS.
    pub fn send(&mut self, config: Config, sample: &Sample, now: Instant) -> bool {
        if config.protocol == Protocol::Off {
            if self.socket.is_some() || self.stats.protocol != Protocol::Off {
                self.reset();
            }
            return false;
        }
        let mut sock = self.socket.take();
        let sent = self.send_with(config, sample, now, |payload, target| {
            // A socket of the target's address family: rebound when the target switches.
            let family_mismatch = sock
                .as_ref()
                .and_then(|s| s.local_addr().ok())
                .is_some_and(|local| local.is_ipv6() != target.is_ipv6());
            if family_mismatch {
                sock = None;
            }
            if sock.is_none() {
                let bind_addr = if target.is_ipv6() {
                    "[::]:0"
                } else {
                    "0.0.0.0:0"
                };
                let s = UdpSocket::bind(bind_addr)?;
                s.set_nonblocking(true)?;
                sock = Some(s);
            }
            sock.as_ref().expect("bound above").send_to(payload, target)
        });
        self.socket = sock;
        sent
    }

    /// Core rate-limiting, encoding and error-classification path, decoupled from [`UdpSocket`]
    /// for deterministic unit testing.
    fn send_with<F>(&mut self, config: Config, sample: &Sample, now: Instant, mut emit: F) -> bool
    where
        F: FnMut(&[u8], SocketAddr) -> io::Result<usize>,
    {
        if config.protocol == Protocol::Off {
            self.reset();
            return false;
        }
        self.stats.protocol = config.protocol;
        self.stats.target = Some(config.target);

        if !self.pacer.due(now, config.rate_hz) || !encode(config.protocol, sample, &mut self.buf) {
            return false;
        }

        match emit(&self.buf, config.target) {
            Ok(_) => {
                self.stats.packets_sent += 1;
                self.stats.last_error = None;
                true
            }
            // Drop cleanly on WouldBlock or Windows ICMP port-unreachable (ConnectionReset)
            // when the receiver isn't listening yet.
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::ConnectionReset) => {
                false
            }
            Err(e) => {
                self.stats.send_errors += 1;
                self.stats.last_error = Some(e.to_string());
                false
            }
        }
    }

    /// One-line summary for the overlay status text.
    pub fn status_line(&self, config: Config) -> String {
        match config.protocol {
            Protocol::Off => "off".into(),
            p => match &self.stats.last_error {
                Some(err) => format!("{} -> {} (err: {err})", p.name(), config.target),
                None => format!(
                    "{} -> {} ({} pkts)",
                    p.name(),
                    config.target,
                    self.stats.packets_sent
                ),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry_export::forza;
    use std::time::Duration;

    #[test]
    fn parses_flexible_target_strings() {
        assert_eq!(parse_target(""), Ok("127.0.0.1:5300".parse().unwrap()));
        assert_eq!(
            parse_target("  127.0.0.1:5300 "),
            Ok("127.0.0.1:5300".parse().unwrap())
        );
        assert_eq!(
            parse_target("localhost:5555"),
            Ok("127.0.0.1:5555".parse().unwrap())
        );
        assert_eq!(
            parse_target("LOCALHOST"),
            Ok("127.0.0.1:5300".parse().unwrap())
        );
        assert_eq!(
            parse_target("192.168.1.42"),
            Ok("192.168.1.42:5300".parse().unwrap())
        );
        assert_eq!(
            parse_target("192.168.1.42:20777"),
            Ok("192.168.1.42:20777".parse().unwrap())
        );
        assert_eq!(parse_target(":5555"), Ok("127.0.0.1:5555".parse().unwrap()));
        assert!(parse_target("192.168.1.999:5300").is_err());
        assert!(parse_target("127.0.0.1:0").is_err());
        assert!(parse_target("127.0.0.1:abc").is_err());
        assert_eq!(
            parse_target("[::1]:5555"),
            Ok("[::1]:5555".parse().unwrap())
        );
    }

    #[test]
    fn rate_limits_and_emits_valid_forza_packets() {
        let target: SocketAddr = "127.0.0.1:5300".parse().unwrap();
        let mut exporter = Exporter::new();
        let cfg = Config {
            protocol: Protocol::ForzaDash,
            target,
            rate_hz: 60,
        };
        let sample = Sample {
            active: true,
            timestamp_ms: 42,
            speed: 25.0,
            rpm: 3500.0,
            rpm_idle: 800.0,
            rpm_max: 7000.0,
            gear: 3,
            ..Sample::default()
        };

        let mut sent: Vec<(SocketAddr, Vec<u8>)> = Vec::new();
        let t0 = Instant::now();
        assert!(exporter.send_with(cfg, &sample, t0, |b, addr| {
            sent.push((addr, b.to_vec()));
            Ok(b.len())
        }));
        // Too soon (5 ms < 16.67 ms): rate-limited.
        assert!(
            !exporter.send_with(cfg, &sample, t0 + Duration::from_millis(5), |b, addr| {
                sent.push((addr, b.to_vec()));
                Ok(b.len())
            })
        );
        // Past interval: sends a second packet.
        assert!(
            exporter.send_with(cfg, &sample, t0 + Duration::from_millis(20), |b, addr| {
                sent.push((addr, b.to_vec()));
                Ok(b.len())
            })
        );
        assert_eq!(exporter.stats().packets_sent, 2);
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0].0, target);
        assert_eq!(sent[0].1.len(), forza::DASH_LEN);
        assert_eq!(i32::from_le_bytes(sent[0].1[0..4].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(sent[0].1[4..8].try_into().unwrap()), 42);
    }

    #[test]
    fn transient_socket_errors_are_ignored_and_real_errors_are_counted() {
        let target: SocketAddr = "127.0.0.1:5300".parse().unwrap();
        let mut exporter = Exporter::new();
        let cfg = Config {
            protocol: Protocol::ForzaHorizon,
            target,
            rate_hz: 60,
        };
        let t0 = Instant::now();
        assert!(!exporter.send_with(cfg, &Sample::default(), t0, |_, _| {
            Err(io::Error::new(
                ErrorKind::ConnectionReset,
                "icmp unreachable",
            ))
        }));
        assert_eq!(exporter.stats().send_errors, 0);
        assert!(exporter.stats().last_error.is_none());

        assert!(!exporter.send_with(
            cfg,
            &Sample::default(),
            t0 + Duration::from_millis(50),
            |_, _| Err(io::Error::new(ErrorKind::PermissionDenied, "blocked"))
        ));
        assert_eq!(exporter.stats().send_errors, 1);
        assert!(exporter.status_line(cfg).contains("err:"));
    }

    #[test]
    fn real_udp_socket_binds_and_sends_without_blocking() {
        let mut exporter = Exporter::new();
        let cfg = Config {
            protocol: Protocol::ForzaDash,
            target: "127.0.0.1:5300".parse().unwrap(),
            rate_hz: 60,
        };
        assert!(exporter.send(cfg, &Sample::default(), Instant::now()));
        assert_eq!(exporter.stats().packets_sent, 1);
        exporter.reset();
        assert_eq!(exporter.stats().protocol, Protocol::Off);
    }

    #[test]
    fn off_does_not_send_and_forza_horizon_emits_packet() {
        let mut exporter = Exporter::new();
        let target: SocketAddr = "127.0.0.1:5300".parse().unwrap();
        let t0 = Instant::now();
        assert!(!exporter.send(
            Config {
                protocol: Protocol::Off,
                target,
                rate_hz: 60,
            },
            &Sample::default(),
            t0
        ));
        assert_eq!(exporter.stats().packets_sent, 0);

        let mut payloads = Vec::new();
        let cfg = Config {
            protocol: Protocol::ForzaHorizon,
            target,
            rate_hz: 60,
        };
        assert!(exporter.send_with(cfg, &Sample::default(), t0, |b, _| {
            payloads.push(b.to_vec());
            Ok(b.len())
        }));
        assert_eq!(payloads.len(), 1);
        assert_eq!(
            payloads[0].len(),
            crate::telemetry_export::forza::HORIZON_LEN
        );
        assert!(exporter.status_line(cfg).contains("1 pkts"));
    }
}
