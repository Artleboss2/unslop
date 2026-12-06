//! Gestion persistante de la configuration.
//!
//! Emplacement : `%APPDATA%\unslop\config.json` (Windows) ou
//! `~/.config/unslop/config.json` (Linux/macOS) via `dirs::config_dir()`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const DEFAULT_MODEL: &str = "meta/llama-3.3-70b-instruct";
pub const DEFAULT_ENDPOINT: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
pub const APP_DIR: &str = "unslop";
pub const CONFIG_FILE: &str = "config.json";

/// Configuration persistante de l'outil.
///
/// Tous les champs sont `#[serde(default)]` : un fichier partiel ou ancien
/// reste lisible et les champs manquants reprennent leurs valeurs par défaut.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub api_key: String,
    pub model: String,
    pub endpoint: String,
    pub temperature: f32,
    pub max_tokens: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: DEFAULT_MODEL.to_string(),
            endpoint: DEFAULT_ENDPOINT.to_string(),
            temperature: 0.4,
            max_tokens: 4096,
        }
    }
}

impl Config {
    /// Vrai si une clé API non vide est enregistrée.
    pub fn connected(&self) -> bool {
        !self.api_key.trim().is_empty()
    }

    /// Nom de modèle nettoyé (jamais vide).
    pub fn model_name(&self) -> &str {
        let m = self.model.trim();
        if m.is_empty() {
            DEFAULT_MODEL
        } else {
            m
        }
    }

    /// Clé masquée pour l'affichage (jamais la clé complète à l'écran).
    pub fn masked_key(&self) -> String {
        let key = self.api_key.trim();
        if key.is_empty() {
            return "—".to_string();
        }
        let chars: Vec<char> = key.chars().collect();
        if chars.len() <= 8 {
            return "•".repeat(chars.len());
        }
        let head: String = chars[..4].iter().collect();
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{head}…{tail}")
    }

    /// Répertoire de configuration de l'utilisateur, s'il est détectable.
    pub fn dir() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join(APP_DIR))
    }

    /// Chemin du fichier de configuration.
    pub fn path() -> Option<PathBuf> {
        Self::dir().map(|d| d.join(CONFIG_FILE))
    }

    /// Chemin par défaut sous forme de texte (pour l'interface).
    pub fn path_display() -> String {
        match Self::path() {
            Some(p) => p.display().to_string(),
            None => "config.json (répertoire introuvable)".to_string(),
        }
    }

    /// Charge la configuration du chemin standard, en la créant au besoin.
    /// Retourne `(config, avertissement éventuel)`.
    pub fn load() -> (Self, Option<String>) {
        match Self::path() {
            Some(path) => Self::load_or_create(&path),
            None => (
                Self::default(),
                Some("Répertoire de configuration introuvable : configuration non persistée.".into()),
            ),
        }
    }

    /// Charge `config.json` ; s'il n'existe pas, l'écrit proprement avec les
    /// valeurs par défaut. Ne panique jamais : tout échec devient un avertissement.
    pub fn load_or_create(path: &Path) -> (Self, Option<String>) {
        if !path.exists() {
            let cfg = Self::default();
            let warning = match cfg.save_to(path) {
                Ok(()) => Some(format!("config.json créé : {}", path.display())),
                Err(e) => Some(format!("Impossible de créer config.json : {e}")),
            };
            return (cfg, warning);
        }

        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<Config>(&raw) {
                Ok(cfg) => (cfg, None),
                Err(e) => {
                    let cfg = Self::default();
                    let warning = match cfg.save_to(path) {
                        Ok(()) => format!(
                            "config.json illisible ({e}) : réinitialisé avec les valeurs par défaut."
                        ),
                        Err(err) => format!("config.json illisible ({e}) et non réécrit : {err}"),
                    };
                    (cfg, Some(warning))
                }
            },
            Err(e) => (
                Self::default(),
                Some(format!("Lecture de config.json impossible : {e}")),
            ),
        }
    }

    /// Sauvegarde atomique dans le fichier standard.
    pub fn save(&self) -> Result<(), String> {
        match Self::path() {
            Some(path) => self.save_to(&path),
            None => Err("Répertoire de configuration introuvable.".to_string()),
        }
    }

    /// Écriture atomique : fichier temporaire synchronisé puis `rename`.
    /// Aucune configuration n'est jamais laissée à moitié écrite sur le disque.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Création de {} impossible : {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Sérialisation de la configuration impossible : {e}"))?;

        let tmp = path.with_extension("json.tmp");
        {
            let mut file = fs::File::create(&tmp)
                .map_err(|e| format!("Création de {} impossible : {e}", tmp.display()))?;
            file.write_all(json.as_bytes())
                .map_err(|e| format!("Écriture de {} impossible : {e}", tmp.display()))?;
            file.write_all(b"\n")
                .map_err(|e| format!("Écriture de {} impossible : {e}", tmp.display()))?;
            file.sync_all()
                .map_err(|e| format!("Synchronisation de {} impossible : {e}", tmp.display()))?;
        }
        fs::rename(&tmp, path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Remplacement de {} impossible : {e}", path.display())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_config_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir()
            .join(format!("unslop-test-{}-{}-{}", tag, std::process::id(), nanos))
            .join("config.json")
    }

    #[test]
    fn missing_file_is_created_with_defaults() {
        let path = temp_config_path("create");
        assert!(!path.exists());

        let (cfg, warning) = Config::load_or_create(&path);
        assert_eq!(cfg, Config::default());
        assert_eq!(cfg.model, DEFAULT_MODEL);
        assert!(!cfg.connected());
        assert!(warning.is_some());
        assert!(path.exists(), "config.json doit être créé sur le disque");

        // Deuxième lecture : plus d'avertissement, valeurs conservées.
        let (again, warning) = Config::load_or_create(&path);
        assert_eq!(again, cfg);
        assert!(warning.is_none());

        let _ = fs::remove_dir_all(path.parent().unwrap_or(Path::new(".")));
    }

    #[test]
    fn api_key_and_model_roundtrip() {
        let path = temp_config_path("roundtrip");
        let mut cfg = Config::default();
        cfg.api_key = "nvapi-test-1234-abcd".to_string();
        cfg.model = "qwen/qwen2.5-coder-32b-instruct".to_string();
        cfg.save_to(&path).expect("la sauvegarde doit réussir");

        let raw = fs::read_to_string(&path).expect("le fichier doit exister");
        assert!(raw.contains("nvapi-test-1234-abcd"));

        let (loaded, warning) = Config::load_or_create(&path);
        assert!(warning.is_none());
        assert_eq!(loaded, cfg);
        assert!(loaded.connected());
        assert_eq!(loaded.api_key.len(), 20);

        // Aucun fichier temporaire ne doit rester après une sauvegarde atomique.
        assert!(!path.with_extension("json.tmp").exists());

        let _ = fs::remove_dir_all(path.parent().unwrap_or(Path::new(".")));
    }

    #[test]
    fn invalid_json_falls_back_to_defaults() {
        let path = temp_config_path("invalid");
        fs::create_dir_all(path.parent().expect("parent")).expect("dossier temporaire");
        fs::write(&path, "{ ceci n'est pas du json").expect("écriture du fixture");

        let (cfg, warning) = Config::load_or_create(&path);
        assert_eq!(cfg, Config::default());
        assert!(warning.is_some());
        // Le fichier a été réinitialisé proprement.
        let raw = fs::read_to_string(&path).expect("fichier lisible");
        assert!(serde_json::from_str::<Config>(&raw).is_ok());

        let _ = fs::remove_dir_all(path.parent().unwrap_or(Path::new(".")));
    }

    #[test]
    fn partial_json_keeps_defaults_for_missing_fields() {
        let path = temp_config_path("partial");
        fs::create_dir_all(path.parent().expect("parent")).expect("dossier temporaire");
        fs::write(&path, r#"{"api_key":"nvapi-partiel"}"#).expect("écriture du fixture");

        let (cfg, warning) = Config::load_or_create(&path);
        assert!(warning.is_none());
        assert_eq!(cfg.api_key, "nvapi-partiel");
        assert_eq!(cfg.model, DEFAULT_MODEL);
        assert_eq!(cfg.endpoint, DEFAULT_ENDPOINT);

        let _ = fs::remove_dir_all(path.parent().unwrap_or(Path::new(".")));
    }

    #[test]
    fn masked_key_never_leaks_the_secret() {
        let mut cfg = Config::default();
        assert_eq!(cfg.masked_key(), "—");
        cfg.api_key = "nvapi-0123456789abcdef".to_string();
        let masked = cfg.masked_key();
        assert!(masked.starts_with("nvap"));
        assert!(masked.ends_with("cdef"));
        assert!(!masked.contains("0123456789"));
    }
}
