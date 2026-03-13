use std::path::PathBuf;

pub struct FileExplorer {
    pub current_dir: PathBuf,
    pub entries: Vec<String>,
    pub selected: usize,
    pub scroll_offset: usize,
}

impl FileExplorer {
    pub fn new() -> Self {
        let mut fe = Self {
            current_dir: std::env::current_dir().unwrap(),
            entries: vec![],
            selected: 0,
            scroll_offset: 0,
        };
        fe.refresh();
        fe
    }

    pub fn refresh(&mut self) {
        self.entries = std::fs::read_dir(&self.current_dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        self.entries.sort();
        if self.current_dir.parent().is_some() {
            self.entries.insert(0, "..".to_string());
        }
    }

    pub fn navigate_up(&mut self) {
        if let Some(parent) = self.current_dir.parent() {
            self.current_dir = parent.to_path_buf();
            self.refresh();
            self.selected = 0;
            self.scroll_offset = 0;
        }
    }

    pub fn enter(&mut self) {
        if self.selected < self.entries.len() {
            let entry = &self.entries[self.selected];
            if entry == ".." {
                self.navigate_up();
            } else {
                let path = self.current_dir.join(entry);
                if path.is_dir() {
                    self.current_dir = path;
                    self.refresh();
                    self.selected = 0;
                    self.scroll_offset = 0;
                }
            }
        }
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.entries.len() as isize;
        if len > 0 {
            self.selected = ((self.selected as isize + delta + len) % len) as usize;
        }
    }
}

pub struct GraphData {
    pub points: Vec<(f64, f64)>,
}

impl GraphData {
    pub fn new() -> Self {
        Self { points: vec![] }
    }

    pub fn update(&mut self) {
        let x = self.points.len() as f64;
        let y = (x * 0.1).sin() + rand::random::<f64>() * 0.5;
        self.points.push((x, y));
        if self.points.len() > 100 {
            self.points.remove(0);
        }
    }
}

pub struct ProgressData {
    pub progress: f64,
}

impl ProgressData {
    pub fn new() -> Self {
        Self { progress: 0.0 }
    }

    pub fn update(&mut self) {
        self.progress += 0.01;
        if self.progress > 1.0 {
            self.progress = 0.0;
        }
    }
}