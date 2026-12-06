# Unslop

**Compilateur de prompts anti-slop, ultra-rapide et léger, écrit en Rust.**

Unslop transforme une idée vague en **mega-prompt chirurgical** — cahier des charges structuré, prêt à coller dans n'importe quel agent de code — en éliminant tout le remplissage générique (« AI slop »). Interface terminal complète, aucune dépendance lourde, aucun runtime async.

Propulsé par l'API gratuite **NVIDIA NIM** (optionnelle : un mode hors-ligne assemble le prompt localement).

```
 _   _              _              _
| | | |_ __   ___  | | ___  _ __  | |
| | | | '_ \ / __| | |/ _ \| '_ \ | |
| |_| | | | |\__ \ | | (_) | |_) ||_|
 \___/|_| |_||___/ |_|\___/| .__/ (_)
                           |_|
```

---

## Pourquoi

Les LLM produisent du code « générique » : dégradés violet/bleu, grilles de trois cartes, slogans creux, `// TODO`. Unslop résout ça en amont : il encode dans le prompt les contraintes techniques et esthétiques exactes que tu veux, sous forme de **formules slash** (`/web`, `/3d_web`, `/godmode`…), puis laisse NVIDIA NIM rédiger le cahier des charges complet.

## Installation

### Installeur Windows (recommandé)

Télécharge `Unslop-Setup-1.0.0.exe` depuis les [releases](https://github.com/Artleboss2/unslop/releases), lance-le : l'assistant affiche « Unslop » en ASCII sur fond noir, écrit lettre par lettre avec des clics de clavier mécaniques, puis les lettres s'allument au rythme de la progression. `unslop.exe` est installé dans `%LOCALAPPDATA%\Programs\Unslop` et **ajouté au PATH utilisateur** : `unslop` fonctionne ensuite dans n'importe quel terminal (aucun droit administrateur requis).

### Depuis les sources

```bash
git clone https://github.com/Artleboss2/unslop
cd unslop
cargo build --release
# binaire : target/release/unslop.exe (Windows) / target/release/unslop
```

### Avec Cargo

```bash
cargo install --path .
```

## Démarrage rapide

```bash
unslop
```

1. `/api nvapi-…` — colle ta clé NVIDIA NIM ([build.nvidia.com](https://build.nvidia.com), gratuit). Elle est sauvegardée immédiatement dans `config.json`.
2. `/model meta/llama-3.3-70b-instruct` — change de modèle gratuit à la volée.
3. Tape ton idée, ajoute des formules avec `/`, puis **Entrée**.
4. **Ctrl+C** copie le mega-prompt, **Ctrl+Q** quitte.

Exemple :

```
/web /scroll_video /3d_web /godmode  site vitrine pour un studio d'architecture à Lyon
```

Sans clé API, Unslop ne plante pas : il assemble localement un mega-prompt structuré à partir des mêmes templates et affiche un bandeau de rappel.

## Interface

| Zone | Rôle |
| --- | --- |
| En-tête | Logo ASCII « Unslop » en dégradé cyan → magenta → vert néon, état de la clé API (`CONNECTÉE` / `MANQUANTE`), modèle actif, raccourcis |
| Viewport | Mega-prompt mis en forme (titres, listes, blocs de code) avec défilement fluide et spinner pendant l'appel réseau |
| Popup | Autocomplétion temps réel au-dessus de la barre de saisie : `↑↓` naviguer, `Tab`/`Entrée` compléter, `Échap` fermer |
| Barre de saisie | Curseur visible, édition complète, historique de session |

### Raccourcis

| Touche | Action |
| --- | --- |
| `Entrée` | Compile le prompt (popup fermé) |
| `↑` `↓` | Naviguer dans le popup |
| `Tab` | Compléter la commande sélectionnée |
| `Échap` | Fermer le popup, ou quitter s'il est fermé |
| `Ctrl+C` / `F2` | Copier le prompt généré (toast de confirmation) |
| `Ctrl+Q` | Quitter proprement et restaurer le terminal |
| `Ctrl+P` / `Ctrl+N` | Historique des prompts |
| `Ctrl+U` | Effacer la ligne |
| `PgUp` / `PgDn` / molette | Défiler le prompt |

## Formules disponibles

### Web, motion design & 3D

| Commande | Effet |
| --- | --- |
| `/web` | Architecture web anti-slop, hiérarchie typographique, grilles asymétriques, micro-interactions physiques |
| `/scroll_video` | Scrollytelling vidéo : GSAP + ScrollTrigger, Lenis, séquences WebP/AVIF sur `<canvas>` ou MP4 scrubbé, pipeline FFmpeg |
| `/3d_web` | Scène 3D temps réel pilotée au scroll : Three.js / R3F + Drei, glTF + Draco, Blender, banques CC0 |
| `/cinematic_ui` | Shaders GLSL, View Transitions API, parallaxe, typographie cinétique découpée sans dépendance payante |
| `/brutalist` | Direction artistique néo-brutaliste : bordures franches, monospace massive, zéro ombre floue |

### Applications natives

| Commande | Effet |
| --- | --- |
| `/desktop_app` | Bureau natif léger — Electron interdit (Tauri 2, egui/iced, Fyne) |
| `/ios_app` | SwiftUI iOS 17+, `@Observable`, HIG, retours haptiques |
| `/apk_app` | Kotlin + Jetpack Compose, MVVM, Material 3, cycle de vie propre |
| `/cli_tool` | Outil terminal POSIX : stdin/stdout/stderr, codes de sortie, `NO_COLOR`, zéro blabla |

### Modificateurs & configuration

| Commande | Effet |
| --- | --- |
| `/godmode` | Architecte senior zéro compromis : code complet, cas limites exhaustifs, zéro TODO |
| `/no_yapping` | L'IA cible ne produit que le résultat, sans introduction ni conclusion |
| `/zero_deps` | APIs natives uniquement, aucune dépendance tierce |
| `/api <clé>` | Enregistre la clé NVIDIA NIM dans `config.json` |
| `/model <nom>` | Change le modèle NIM et le persiste |

## Configuration

`config.json` est créé automatiquement au premier lancement :

- Windows : `%APPDATA%\unslop\config.json`
- Linux / macOS : `~/.config/unslop/config.json`

```json
{
  "api_key": "nvapi-…",
  "model": "meta/llama-3.3-70b-instruct",
  "endpoint": "https://integrate.api.nvidia.com/v1/chat/completions",
  "temperature": 0.4,
  "max_tokens": 4096
}
```

Écriture **atomique** (fichier temporaire + `rename`) : aucune configuration partielle sur le disque, aucun `unwrap()` capable de faire tomber l'application. Un JSON corrompu est réinitialisé proprement avec un avertissement dans l'interface.

## Architecture

```
src/
├── main.rs        boucle d'événements crossterm, threads natifs, historique, presse-papier
├── ui.rs          rendu ratatui : logo dégradé, viewport, popup, spinner, toasts
├── commands.rs    catalogue des formules, filtrage d'autocomplétion, assemblage anti-slop
├── nim_client.rs  client HTTP synchrone ureq, prompt système expert, erreurs explicites
└── config.rs      config.json : chargement, création, sauvegarde atomique
installer/
├── unslop.iss     installeur Inno Setup : intro ASCII animée + sons de clavier
├── gen_assets.py  génération des clics WAV, de l'icône et des bitmaps
└── assets/        assets générés
```

## Performance

Conçue pour un Lenovo ThinkPad X250 (Core 5ᵉ génération, RAM limitée) :

- **Zéro runtime async** : pas de `tokio`, uniquement `std::thread::spawn` + `mpsc::channel`.
- Un seul thread réseau à la demande, l'UI ne gèle jamais (spinner animé à 70 ms).
- Profil release agressif : `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.
- Dépendances volontairement minimalistes : `ratatui`, `crossterm`, `ureq`, `serde`, `serde_json`, `dirs`, `arboard`.

## Développement

```bash
cargo check          # compilation rapide
cargo test           # tests unitaires (commandes, config, prompts, rendu)
cargo build --release
```

### Installeur

```bash
python installer/gen_assets.py                      # clics WAV, icône, bitmaps
iscc installer/unslop.iss                           # → dist/Unslop-Setup-1.0.0.exe
```

## Licence

MIT — voir [LICENSE](LICENSE).
