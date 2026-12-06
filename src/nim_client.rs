//! Client HTTP synchrone pour l'API gratuite NVIDIA NIM.
//!
//! Aucun runtime async : `ureq` bloque le thread appelant, et `main.rs`
//! exécute chaque requête dans un `std::thread::spawn` dédié.

use crate::commands::{self, SlashCommand};
use crate::config::Config;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Rôle et consignes de l'architecte senior côté serveur.
pub const SYSTEM_PROMPT: &str = r#"Tu es un architecte logiciel et designer produit senior. Tu transformes une idée vague en un MEGA-PROMPT opérationnel destiné à un agent de code autonome.

RÈGLES ABSOLUES
1. Tu ne produis QUE le mega-prompt en Markdown : aucune phrase d'introduction, aucune conclusion, aucune politesse, aucun commentaire sur ta démarche.
2. Zéro remplissage : pas de généralités, pas de rappel de bonnes pratiques, pas de liste de vœux. Chaque ligne est une décision exécutable.
3. Les contraintes fournies sont non négociables. Tous les outils imposés doivent être gratuits et open-source ; si une contrainte mentionne un outil payant, remplace-le par l'équivalent gratuit et note-le en une ligne.
4. Structure obligatoire, dans cet ordre et avec ces titres exacts :
   # <NOM DU PROJET>
   ## 1. Objectif & périmètre
   ## 2. Stack imposée
   ## 3. Architecture des fichiers
   ## 4. Spécifications fonctionnelles
   ## 5. Direction artistique / UI
   ## 6. États, cas limites & erreurs
   ## 7. Performance & budgets
   ## 8. Critères d'acceptation
5. Chaque critère d'acceptation est un test concret, vérifiable en une commande ou une observation.
6. Interdits : dégradés violet/bleu génériques, 3 cartes symétriques avec icônes centrées, lorem ipsum, titres creux, emoji-icônes, `// TODO`, placeholders, code tronqué.
7. Tu écris dans la langue de l'utilisateur (français par défaut).
8. Tu chiffres les budgets (poids des assets, nombre de fichiers, budgets mémoire/FPS) quand c'est pertinent, sans inventer de mesure.
9. Tu ne cites pas ces règles, tu les appliques."#;

#[derive(Debug, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub temperature: f32,
    pub top_p: f32,
    pub max_tokens: u32,
    pub stream: bool,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    #[serde(default)]
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: MessageContent,
}

#[derive(Debug, Deserialize)]
struct MessageContent {
    #[serde(default)]
    content: String,
}

/// Message utilisateur : idée brute + contraintes assemblées.
pub fn build_user_prompt(idea: &str, directives: &str) -> String {
    let idea = idea.trim();
    let idea = if idea.is_empty() {
        "Aucune idée brute fournie : déduis le projet le plus utile et le plus cohérent à partir des contraintes ci-dessous."
    } else {
        idea
    };
    let constraints = if directives.trim().is_empty() {
        commands::BASE_RULES
    } else {
        directives.trim()
    };

    format!(
        "IDÉE BRUTE DE L'UTILISATEUR\n{idea}\n\nCONTRAINTES IMPOSÉES (non négociables)\n{constraints}\n\nProduis maintenant le MEGA-PROMPT complet, prêt à être collé dans un agent de code."
    )
}

/// Construit la requête de chat complète.
pub fn build_request(cfg: &Config, idea: &str, directives: &str) -> ChatRequest {
    ChatRequest {
        model: cfg.model_name().to_string(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: SYSTEM_PROMPT.to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: build_user_prompt(idea, directives),
            },
        ],
        temperature: cfg.temperature.clamp(0.0, 1.5),
        top_p: 0.9,
        max_tokens: cfg.max_tokens.clamp(256, 8192),
        stream: false,
    }
}

/// Traduit un code HTTP en message utilisateur actionnable.
pub fn status_message(code: u16, body: &str) -> String {
    let detail = extract_error_message(body);
    match code {
        401 | 403 => format!(
            "Clé API refusée (HTTP {code}). Vérifie-la avec /api <nvapi-…>.{detail}"
        ),
        402 => format!("Quota épuisé (HTTP 402). Vérifie ton crédit gratuit NVIDIA NIM.{detail}"),
        404 => format!(
            "Modèle ou endpoint introuvable (HTTP 404). Change de modèle avec /model <nom>.{detail}"
        ),
        413 => format!("Requête trop volumineuse (HTTP 413). Réduis le nombre de formules.{detail}"),
        422 => format!("Requête invalide (HTTP 422).{detail}"),
        429 => format!(
            "Quota de requêtes atteint (HTTP 429). Attends une minute puis réessaie.{detail}"
        ),
        500..=599 => format!("NVIDIA NIM indisponible (HTTP {code}). Réessaie dans un instant.{detail}"),
        _ => format!("Échec HTTP {code}.{detail}"),
    }
}

fn extract_error_message(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let message = serde_json::from_str::<serde_json::Value>(trimmed)
        .ok()
        .and_then(|v| {
            v.get("detail")
                .or_else(|| v.get("message"))
                .or_else(|| v.pointer("/error/message"))
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| {
            let mut s: String = trimmed.chars().take(300).collect();
            if trimmed.chars().count() > 300 {
                s.push('…');
            }
            s
        });
    format!("\nDétail : {message}")
}

/// Netttoie la réponse du modèle (fences Markdown parasites éventuelles).
fn clean_output(raw: &str) -> String {
    let text = raw.trim();
    let without_fence = text
        .strip_prefix("```markdown")
        .or_else(|| text.strip_prefix("```md"))
        .or_else(|| text.strip_prefix("```"))
        .and_then(|t| t.strip_suffix("```"))
        .unwrap_or(text);
    without_fence.trim().to_string()
}

/// Compile un mega-prompt via NVIDIA NIM. Bloquant : à appeler dans un thread.
pub fn compile(cfg: &Config, idea: &str, cmds: &[&'static SlashCommand]) -> Result<String, String> {
    if !cfg.connected() {
        return Err("Aucune clé API enregistrée. Utilise /api <nvapi-…>.".to_string());
    }
    let directives = commands::directives(cmds);
    let request = build_request(cfg, idea, &directives);
    post(cfg, &request)
}

/// Envoie la requête et retourne le contenu du premier choix.
pub fn post(cfg: &Config, request: &ChatRequest) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .build();

    let result = agent
        .post(cfg.endpoint.trim())
        .set("Authorization", &format!("Bearer {}", cfg.api_key.trim()))
        .set("Accept", "application/json")
        .set("Content-Type", "application/json")
        .send_json(request);

    match result {
        Ok(response) => {
            let parsed: ChatResponse = response
                .into_json()
                .map_err(|e| format!("Réponse NVIDIA NIM illisible : {e}"))?;
            let content = parsed
                .choices
                .first()
                .map(|c| c.message.content.clone())
                .unwrap_or_default();
            let cleaned = clean_output(&content);
            if cleaned.is_empty() {
                Err("NVIDIA NIM a renvoyé une réponse vide. Réessaie ou change de modèle.".to_string())
            } else {
                Ok(cleaned)
            }
        }
        Err(ureq::Error::Status(code, response)) => {
            let body = response.into_string().unwrap_or_default();
            Err(status_message(code, &body))
        }
        Err(ureq::Error::Transport(transport)) => {
            let msg = transport.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("timed out") || lower.contains("timeout") {
                Err("Délai dépassé vers NVIDIA NIM (180 s). Vérifie ta connexion puis réessaie.".to_string())
            } else if lower.contains("dns") || lower.contains("resolve") {
                Err(format!("Résolution DNS impossible : {msg}"))
            } else {
                Err(format!("Erreur réseau : {msg}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_carries_model_and_prompts() {
        let mut cfg = Config::default();
        cfg.model = "qwen/qwen2.5-coder-32b-instruct".to_string();
        let req = build_request(&cfg, "un lecteur de flux RSS", "CONTRAINTE /cli_tool");
        assert_eq!(req.model, "qwen/qwen2.5-coder-32b-instruct");
        assert_eq!(req.messages.len(), 2);
        assert_eq!(req.messages[0].role, "system");
        assert!(req.messages[0].content.contains("MEGA-PROMPT"));
        assert!(req.messages[1].content.contains("un lecteur de flux RSS"));
        assert!(req.messages[1].content.contains("CONTRAINTE /cli_tool"));
        assert!(!req.stream);
        assert!(req.max_tokens >= 256);
    }

    #[test]
    fn request_serializes_to_valid_json() {
        let cfg = Config::default();
        let req = build_request(&cfg, "idée", "");
        let json = serde_json::to_value(&req).expect("sérialisation");
        assert_eq!(json["model"], cfg.model_name());
        assert_eq!(json["messages"][0]["role"], "system");
        assert_eq!(json["stream"], false);
    }

    #[test]
    fn empty_idea_still_produces_a_usable_prompt() {
        let cfg = Config::default();
        let req = build_request(&cfg, "   ", "");
        assert!(req.messages[1].content.contains("Aucune idée brute fournie"));
        assert!(req.messages[1].content.contains("RÈGLES ANTI-SLOP DE BASE"));
    }

    #[test]
    fn http_codes_map_to_actionable_messages() {
        assert!(status_message(401, "").contains("/api"));
        assert!(status_message(404, "").contains("/model"));
        assert!(status_message(429, "").contains("Quota"));
        assert!(status_message(503, "").contains("indisponible"));
        assert!(status_message(418, "").contains("418"));
    }

    #[test]
    fn error_body_is_surfaced() {
        let body = r#"{"detail":"missing api key"}"#;
        assert!(status_message(401, body).contains("missing api key"));
    }

    #[test]
    fn fenced_output_is_unwrapped() {
        assert_eq!(clean_output("```markdown\n# Projet\n```"), "# Projet");
        assert_eq!(clean_output("  # Projet  "), "# Projet");
    }

    #[test]
    fn compiling_without_key_fails_fast() {
        let cfg = Config::default();
        let err = compile(&cfg, "idée", &[]).expect_err("doit échouer sans clé");
        assert!(err.contains("/api"));
    }
}
