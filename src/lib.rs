// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-xorg-server — X display output configuration manager.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayError {
    EmptyName,
    Duplicate(String),
    NotFound(String),
    InvalidMode(String),
}

impl fmt::Display for DisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "output name must not be empty"),
            Self::Duplicate(n) => write!(f, "duplicate output: {n}"),
            Self::NotFound(n) => write!(f, "output not found: {n}"),
            Self::InvalidMode(m) => write!(f, "invalid mode: {m}"),
        }
    }
}

impl std::error::Error for DisplayError {}

/// A video mode like "1920x1080@60".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoMode {
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
}

impl VideoMode {
    pub fn parse(s: &str) -> Result<Self, DisplayError> {
        // Accept "1920x1080", "1920x1080@60", "1920x1080_60"
        let s = s.trim();
        let (geom, hz) = match s.split_once('@') {
            Some((g, h)) => (
                g,
                h.parse::<u32>()
                    .map_err(|_| DisplayError::InvalidMode(s.into()))?,
            ),
            None => match s.split_once('_') {
                Some((g, h)) => (
                    g,
                    h.parse::<u32>()
                        .map_err(|_| DisplayError::InvalidMode(s.into()))?,
                ),
                None => (s, 60),
            },
        };
        let (w, h) = geom
            .split_once('x')
            .ok_or_else(|| DisplayError::InvalidMode(s.into()))?;
        Ok(Self {
            width: w.parse().map_err(|_| DisplayError::InvalidMode(s.into()))?,
            height: h.parse().map_err(|_| DisplayError::InvalidMode(s.into()))?,
            refresh_hz: hz,
        })
    }
}

impl std::fmt::Display for VideoMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}@{}", self.width, self.height, self.refresh_hz)
    }
}

/// A configured display output (monitor).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayOutput {
    pub name: String,
    pub mode: VideoMode,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
    pub enabled: bool,
    /// Relative position hint: left-of/right-of/above/below another output.
    pub relative_to: Option<(String, String)>,
}

impl DisplayOutput {
    pub fn new(name: impl Into<String>, mode: VideoMode) -> Result<Self, DisplayError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(DisplayError::EmptyName);
        }
        Ok(Self {
            name,
            mode,
            x: 0,
            y: 0,
            primary: false,
            enabled: true,
            relative_to: None,
        })
    }
}

/// Multi-output display configuration.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct DisplayManager {
    outputs: BTreeMap<String, DisplayOutput>,
}

impl DisplayManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, out: DisplayOutput) -> Result<(), DisplayError> {
        if self.outputs.contains_key(&out.name) {
            return Err(DisplayError::Duplicate(out.name));
        }
        self.outputs.insert(out.name.clone(), out);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&DisplayOutput, DisplayError> {
        self.outputs
            .get(name)
            .ok_or_else(|| DisplayError::NotFound(name.to_string()))
    }

    pub fn get_mut(&mut self, name: &str) -> Result<&mut DisplayOutput, DisplayError> {
        self.outputs
            .get_mut(name)
            .ok_or_else(|| DisplayError::NotFound(name.to_string()))
    }

    pub fn remove(&mut self, name: &str) -> Result<DisplayOutput, DisplayError> {
        self.outputs
            .remove(name)
            .ok_or_else(|| DisplayError::NotFound(name.to_string()))
    }

    /// Ensure at most one primary: setting primary on `name` clears others.
    pub fn set_primary(&mut self, name: &str) -> Result<(), DisplayError> {
        for o in self.outputs.values_mut() {
            o.primary = false;
        }
        self.get_mut(name)?.primary = true;
        Ok(())
    }

    pub fn names(&self) -> Vec<&str> {
        self.outputs.keys().map(String::as_str).collect()
    }

    pub fn enabled(&self) -> Vec<&DisplayOutput> {
        self.outputs.values().filter(|o| o.enabled).collect()
    }

    /// Total desktop geometry bounding box of enabled outputs.
    pub fn desktop_bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let mut it = self.enabled().into_iter();
        let first = it.next()?;
        let (mut x0, mut y0) = (first.x, first.y);
        let (mut x1, mut y1) = (
            first.x + first.mode.width as i32,
            first.y + first.mode.height as i32,
        );
        for o in it {
            x0 = x0.min(o.x);
            y0 = y0.min(o.y);
            x1 = x1.max(o.x + o.mode.width as i32);
            y1 = y1.max(o.y + o.mode.height as i32);
        }
        Some((x0, y0, x1 - x0, y1 - y0))
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mode_parse_aaa() {
        let m = VideoMode::parse("1920x1080@144").unwrap();
        assert_eq!((m.width, m.height, m.refresh_hz), (1920, 1080, 144));
        assert_eq!(m.to_string(), "1920x1080@144");
        assert!(VideoMode::parse("bad").is_err());
    }

    #[test]
    fn test_add_and_get_output_aaa() {
        let mut d = DisplayManager::new();
        let o = DisplayOutput::new("HDMI-1", VideoMode::parse("1920x1080").unwrap()).unwrap();
        d.add(o).unwrap();
        assert_eq!(d.get("HDMI-1").unwrap().mode.width, 1920);
    }

    #[test]
    fn test_single_primary_aaa() {
        let mut d = DisplayManager::new();
        for n in ["DP-1", "HDMI-1"] {
            d.add(DisplayOutput::new(n, VideoMode::parse("2560x1440").unwrap()).unwrap())
                .unwrap();
        }
        d.set_primary("DP-1").unwrap();
        d.set_primary("HDMI-1").unwrap();
        assert!(!d.get("DP-1").unwrap().primary);
        assert!(d.get("HDMI-1").unwrap().primary);
    }

    #[test]
    fn test_desktop_bounds_aaa() {
        let mut d = DisplayManager::new();
        let mut a = DisplayOutput::new("DP-1", VideoMode::parse("1920x1080").unwrap()).unwrap();
        a.x = 0;
        let mut b = DisplayOutput::new("HDMI-1", VideoMode::parse("1920x1080").unwrap()).unwrap();
        b.x = 1920;
        d.add(a).unwrap();
        d.add(b).unwrap();
        assert_eq!(d.desktop_bounds(), Some((0, 0, 3840, 1080)));
    }

    #[test]
    fn test_json_roundtrip_aaa() {
        let mut d = DisplayManager::new();
        d.add(DisplayOutput::new("DP-1", VideoMode::parse("3840x2160@60").unwrap()).unwrap())
            .unwrap();
        let back = DisplayManager::from_json(&d.to_json().unwrap()).unwrap();
        assert_eq!(back.names(), vec!["DP-1"]);
    }
}
