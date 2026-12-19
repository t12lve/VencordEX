# 🚀 VencordEX • Discord Auto-Patcher & Suite Standalone

<p align="center">
  <img src="https://raw.githubusercontent.com/Vendicated/Vencord/main/src/assets/icon.png" width="100" height="100" alt="Vencord Logo"/>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/langage-Rust-000000?logo=rust&logoColor=white" alt="Langage : Rust"/>
  <img src="https://img.shields.io/badge/version-1.2.0-5865F2" alt="Version 1.2.0"/>
</p>

<p align="center">
  <b>Le lanceur autonome qui maintient Vencord injecté après chaque mise à jour de Discord.</b><br>
  <i>Écrit en Rust : lanceur, préchargeur, Centre de Contrôle, service silencieux et installeur Windows.</i>
</p>

<p align="center">
  <a href="https://t12lve.github.io/VencordEX/">🌐 Guide interactif (GitHub Pages)</a> •
  <a href="CHANGELOG.md">📜 Changelog</a> •
  <a href="#-politique-de-lapplication--éthique">🛡️ Politique & Éthique</a> •
  <a href="#-crédits-et-hommage-à-vencord">💖 Crédits à Vencord</a> •
  <a href="#-fonctionnalités">✨ Fonctionnalités</a> •
  <a href="#-téléchargements--installation">📦 Installation</a>
</p>

---

## 🦀 Écrit en Rust

Depuis la version 1.2.0, **tout VencordEX est écrit en Rust** : le lanceur (`VencordEX.exe`), le centre de contrôle (`VencordEXSettings.exe`), le service silencieux (`--service`, `--update`) et l'installeur (`VencordEX-Setup.exe`). Les sources sont dans [`rust/`](rust/) (crates `vencordex-ui`, `vencordex`, `vencordex-setup`).

Le code Vencord upstream (TypeScript/JavaScript/CSS) et les anciennes applications C# restent dans le dépôt comme référence, mais sont exclus des statistiques de langage par [`.gitattributes`](.gitattributes) (`linguist-vendored`) : **GitHub affiche Rust comme langage principal du dépôt**.

---

## 📜 Politique de l'Application & Éthique

### 🎯 La Raison d'être de VencordEX
Sous Windows, chaque mise à jour automatique de Discord (gérée par *Squirrel Updater*) recrée un nouveau répertoire `app-1.0.xxxx` contenant le fichier `app.asar` d'origine non patché. Résultat : Vencord "disparaît" silencieusement après une mise à jour, obligeant l'utilisateur à réexécuter manuellement l'installateur.

**VencordEX a été conçu pour éliminer définitivement cette corvée.**

### 🛡️ Nos Engagements & Principes :
1. **Compagnon, pas un remplacement** :  
   VencordEX n'est **PAS** un fork divergent du code de Vencord. C'est un wrapper / gardien de démarrage léger (~7 Mo) sous Windows qui veille à ce que l'injection officielle de Vencord reste active au fil des mises à jour de Discord.
2. **Utilisation des binaires officiels** :  
   VencordEX télécharge et utilise exclusivement l'utilitaire officiel [`VencordInstallerCli`](https://github.com/Vencord/Installer) et les distributions officielles de Vencord hébergées sur GitHub.
3. **Zéro Télémétrie, Zéro Espionnage, 100% Local** :  
   Aucune donnée personnelle n'est collectée, traquée ou transmise. Le code source est intégralement public et transparent.
4. **Performance Absolue (Zéro ralentissement)** :  
   Lorsque Discord est déjà patché (99% du temps), VencordEX lance Discord en moins de **20 millisecondes** et quitte immédiatement la mémoire vive. Aucune fenêtre ne s'affiche et aucun processus ne tourne en tâche de fond.

---

## 💖 Crédits et Hommage à Vencord

> ### 👑 Tout le mérite revient à l'équipe de Vencord !
> 
> **VencordEX ne serait rien sans le travail remarquable de [Vendicated](https://github.com/Vendicated) et de l'ensemble des contributeurs du projet [Vencord](https://github.com/Vendicated/Vencord).**
>
> Vencord est sans conteste le client mod Discord le plus élégant, rapide, léger et sécurisé jamais créé. Les plus de 100 plugins intégrés, l'isolation sandboxée, la compatibilité cross-plateforme et le support instantané des mises à jour Discord sont l'œuvre de leur talent.
>
> 🔗 **Ressources officielles de Vencord :**
> - **Site officiel** : [vencord.dev](https://vencord.dev)
> - **Dépôt GitHub** : [github.com/Vendicated/Vencord](https://github.com/Vendicated/Vencord)
> - **Communauté Discord** : [discord.gg/D9uwnFnqmd](https://discord.gg/D9uwnFnqmd)
>
> *Si vous appréciez Vencord, n'hésitez pas à soutenir le projet officiel et à leur donner une étoile sur GitHub !*

---

## ✨ Fonctionnalités de VencordEX

- ⚡ **Auto-Patch Silencieux & Résilience Discord** : Détecte au lancement si Discord a été mis à jour et réinjecte Vencord avant que Discord n'apparaisse. Sécurise le démarrage contre les crashs internes du runtime Discord (`EnvironmentNotInitialized`).
- 🔄 **Mise à jour Automatique Silencieuse** : L'installeur enregistre une tâche planifiée Windows (`VencordEX Update`, toutes les 10 minutes) et chaque lancement vérifie les releases de [t12lve/VencordEX](https://github.com/t12lve/VencordEX). Une nouvelle version est téléchargée, vérifiée (taille, en-tête PE, SHA-256 si fourni par GitHub) puis appliquée en arrière-plan sans fenêtre ni UAC. Le Centre de Contrôle garde aussi le bouton manuel « Installer vX.Y.Z ».
- 🎨 **Préchargeur Fluide (Motion Preloader)** : Un écran de chargement moderne et soigné avec compteur `00%` ➔ `100%`, dégradé dynamique et signature :  
  `t12lve le vibecodeur de l'extreme`.
- 🛡️ **Dialogue Intelligent (Discord déjà ouvert)** :  
  Si Discord est déjà en cours d'utilisation lors d'une détection de mise à jour, VencordEX ne coupe jamais votre appel vocal sans prévenir. Une boîte de dialogue vous propose :
  - **⚡ Oui, redémarrer** : Ferme proprement la session, patche et relance Discord.
  - **⏱ Au prochain lancement** : Patche en tâche de fond et conserve votre appel / session active sans interruption.
- 🎛️ **Centre de Contrôle Dédié (`VencordEXSettings.exe`)** :
  - **🔄 Mise à Jour en 1 clic** : Indicateur de version en direct (`v1.2.0`), vérification instantanée et auto-swap sécurisé.
  - **🔗 Gestion des Raccourcis** : Patcher ou restaurer les raccourcis Windows (Menu Démarrer, dossier `Discord Inc`, Barre des tâches, Bureau).
  - **⚡ Intégration d'OpenAsar** : Installer ou retirer OpenAsar en 1 clic pour optimiser les performances de Discord.
  - **🛡️ Restauration Discord** : Dépatcher Discord à 100% pour revenir à la version officielle originale.
  - **💾 Sauvegarde & Restauration de vos Préférences** : Exporte vos plugins activés (`settings.json`), votre CSS rapide (`quickCss.css`) et tous vos thèmes (`.theme.css`) dans une archive ZIP horodatée réimportable en 1 clic.
- 📦 **Véritable Installeur Windows (`VencordEX-Setup.exe`)** :  
  Installe VencordEX dans `C:\Program Files\VencordEX` avec élévation Administrateur, enregistre la tâche de mise à jour automatique, remplace les instances en cours lors d'une réinstallation et s'enregistre dans **« Applications et fonctionnalités »** de Windows pour une désinstallation propre.
- ⚙️ **Service silencieux (`--service`)** :
  Vérifie et réapplique le patch Vencord sans interface, puis lance Discord. Les lanceurs `auto-patcher/` (`.vbs` / `.ps1`) délèguent à ce mode Rust.

---

## 📦 Téléchargements & Utilisation

Téléchargez la dernière version dans le dossier [`prod/`](prod/) :

| Fichier | Utilisation |
| :--- | :--- |
| **`VencordEX-Setup.exe`** | **Recommandé** : L'installeur Windows officiel. Double-cliquez pour installer dans `C:\Program Files\VencordEX`. |
| **`VencordEX.exe`** | Version portable autonome : lance et auto-patche Discord sans installation. |
| **`VencordEXSettings.exe`** | Version portable : ouvre directement le Centre de Contrôle et les paramètres. |
| **`Mode-Operatoire.html`** | Le guide interactif hors-ligne avec simulateur web de préchargeur. |

---

## 🛠️ Compilation depuis les sources

Le lanceur (`VencordEX.exe`), le Centre de Contrôle (`VencordEXSettings.exe`), le service silencieux (`--service`) et l'installeur (`VencordEX-Setup.exe`) sont écrits en Rust (egui/eframe). Les anciens projets C# `VencordLauncherApp/` et `VencordSetupApp/` restent dans le dépôt uniquement comme référence historique.

Prérequis : [Rust stable](https://rustup.rs/) (édition 2024) et les outils de compilation MSVC (Visual Studio Build Tools) avec le SDK Windows.

```powershell
# 1. Compiler et tester le lanceur, le centre de contrôle et l'interface partagée
cd rust
cargo test -p vencordex
cargo build --release -p vencordex

# 2. Déployer le binaire (VencordEXSettings.exe est une copie de VencordEX.exe)
copy target\release\VencordEX.exe ..\prod\VencordEX.exe
copy target\release\VencordEX.exe ..\prod\VencordEXSettings.exe

# 3. Compiler l'installeur Windows (embarque ..\prod\VencordEX.exe)
cargo build --release -p vencordex-setup
copy target\release\VencordEX-Setup.exe ..\prod\VencordEX-Setup.exe
```

Structure du workspace `rust/` :

| Crate | Rôle |
| :--- | :--- |
| `ui/` | Thème, typographie, icônes et composants partagés (`vencordex-ui`) |
| `launcher/` | `VencordEX.exe` : lanceur, préchargeur, dialogue de mise à jour, Centre de Contrôle, mode `--service`, auto-update GitHub |
| `setup/` | `VencordEX-Setup.exe` : assistant d'installation (Program Files, raccourcis, désinstallation) |

Modes utiles de `VencordEX.exe` : `--gui` (Centre de Contrôle), `--service` (auto-patch silencieux puis lancement de Discord), `--update` (vérification et mise à jour silencieuse, utilisé par la tâche planifiée et à chaque lancement), `--apply-update` (relais interne de remplacement des binaires), `--force` / `--repair` (réappliquer le patch), `--test` et `--test --test-confirm` (aperçu de l'interface sans toucher à Discord), `--uninstall`.

---

<p align="center">
  Développé avec passion par <b>t12lve le vibecodeur de l'extreme</b>.<br>
  Basé sur le travail exceptionnel de <b>Vendicated & la communauté Vencord</b>.
</p>
