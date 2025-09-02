#![no_main]

// CLI Utils to auto-register .xinitWM ~/.cache/XLDM/
// Created by Namilsk https://github.com/Namilsk 

use std::{env, fs, io}; 
use std::{path::Path, collections::HashSet, process::Command}; 
 
// 1: linux
// 2: freebsd 
// 3: openbsd
// All other plastforms is not supported 

pub fn handle_os() -> Result<u8, io::Error> {
    match env::consts::OS {
        "linux" => Ok(1),
        "freebsd" => Ok(2), 
        "openbsd" => Ok(2), 
        _ => {
            Err(io::Error::new(io::ErrorKind::Unsupported, format!("ERROR: This platform ({}) isn't supported", env::consts::OS)))
        }
    }
} 

/*  
 *  Usage: 
 *
 *  match handle_os() { 
 *      Ok(osID) => prinln!("Supported"), 
 *      Err(e) => eprintln!("Error: {}", e)
 *  }
 *
 */

#[cfg(unix)]
fn is_executable<P: AsRef<Path>>(path: P) -> bool {
    use std::os::unix::fs::MetadataExt;
    if let Ok(metadata) = fs::metadata(path) {
        let mode = metadata.mode();
        // S_IXUSR = 0o100, S_IXGRP = 0o010, S_IXOTH = 0o001
        mode & 0o111 != 0
    } else {
        false
    } 

}

fn get_path_dirs() -> Vec<String> {
    match env::var("PATH") {
        Ok(path_var) => {
            path_var.split(':').map(|s| s.to_string()).collect()
        }
        Err(_) => {
            eprintln!("ERROR: $PATH empty or not readable.");
            vec![] 
        }
    }
}

const KNOWN_DE_WM_NAMES: &[&str] = &[
// Desktop environments 
    "gnome-session", "gnome-session-binary",
    "startkde", "ksmserver", 
    "xfce4-session", 
    "mate-session",
    "lxsession", "lxqt-session", 
    "enlightenment_start", "enlightenment", 
    "cinnamon-session", 

// Window Managers (Standalone or used with session)
    "i3", "i3-with-shmlog", 
    "openbox", "openbox-session", 
    "awesome", 
    "dwm", 
    "bspwm", 
    "kwin", "kwin_x11", "kwin_wayland", 
    "xfwm4", 
    "metacity", "mutter", 
    "xmonad", 
    "qtile", 
    "herbstluftwm", 
    "fluxbox", 
    "fvwm", 
    "pekwm",
    "icewm", 
    "wmaker", 
];

fn find_de_wm_path() -> Result<()> { 
    let entries; 
/*
    match handle_os() {
        1 => entries = fs::read_dir("/usr/bin/")?, 
        2|3 => entries = fs::read_dir("/usr/local/bin/"), 
        _ = > eprintln!("ERROR: {}", e)
    }
*/     
    

    let mut found_de_wm = HashSet::new();
    let path_dirs = get_path_dirs();
    let known_names: HashSet<&str> = KNOWN_DE_WM_NAMES.iter().cloned().collect();

    for dir in path_dirs {
        let dir_path = Path::new(&dir);
        if dir_path.exists() && dir_path.is_dir() {
            
            if let Ok(entries) = fs::read_dir(dir_path) {
                for entry in entries {
                    if let Ok(entry) = entry {
                        let file_path = entry.path();
                        if let Some(file_name_osstr) = file_path.file_name() {
                            let file_name = file_name_osstr.to_string_lossy();
                            if known_names.contains(file_name.as_ref()) && is_executable(&file_path) {
                                found_de_wm.insert(file_name.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(found_de_wm)
}

// To many if`s :c

fn is_desktop_entry_de_wm<P: AsRef<Path>>(desktop_file_path: P) -> io::Result<bool> {
    let content = fs::read_to_string(desktop_file_path)?;
    let mut is_session = false;
    let mut is_application = false;
    let mut exec_field = String::new();

    for line in content.lines() {
        let trimmed_line = line.trim();
        if trimmed_line.starts_with("Type=") {
            if trimmed_line == "Type=Application" {
                is_application = true;
            }
        } else if trimmed_line.starts_with("X-SessionManager=") || 
                  trimmed_line.starts_with("X-KDE-SessionManager=") ||
                  trimmed_line.starts_with("X-GNOME-Autostart-Phase=Initialization") { 
            is_session = true;
        } else if trimmed_line.starts_with("Exec=") {
            exec_field = trimmed_line[5..].to_string(); 
        }
    }


    Ok(is_application && (is_session || !exec_field.is_empty()))
}

fn find_de_wm_desktop_entries() -> io::Result<HashSet<String>> {
    let mut found_desktop_entries = HashSet::new();
    
    
    let desktop_paths = vec![
        "/usr/share/applications/".to_string(),
        "/usr/local/share/applications/".to_string(),
    ];
    
    
    if let Ok(home) = env::var("HOME") {
        let user_desktop_path = format!("{}/.local/share/applications/", home);
        if Path::new(&user_desktop_path).exists() {
             desktop_paths.push(user_desktop_path);
        }
    }

    for path_str in desktop_paths {
        let path = Path::new(&path_str);
        if path.exists() && path.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                for entry in entries {
                    if let Ok(entry) = entry {
                        let file_path = entry.path();
                        if file_path.extension().and_then(|s| s.to_str()) == Some("desktop") {
                             if let Ok(is_de_wm) = is_desktop_entry_de_wm(&file_path) {
                                if is_de_wm {
                                    if let Some(file_name) = file_path.file_stem() {
                                        found_desktop_entries.insert(file_name.to_string_lossy().to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(found_desktop_entries)
}

fn generate_xinit() -> Result<()> {
    match find_de_wm_in_path() {
        Ok(de_wms) => {
            if de_wms.is_empty() { 
                println("WARNING: Not foudnded installed wms.");
            } else {
                println!("OK: Founded WMs in PATH:")
                for name in &de_wms {
                    println!("    - {}", name); 
                }
            }
        }, 

        Err(e) => println("ERROR: {}. Trying other wm search types", e);

}
