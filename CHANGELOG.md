# 📜 Journal des modifications (Changelog) - VencordEX

Toutes les modifications notables apportées au projet **VencordEX** sont documentées dans ce fichier.

Le format est basé sur [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/),
et ce projet adhère au [Semantic Versioning](https://semver.org/lang/fr/).

---

## [1.2.0] - 2026-12-19

### 🔄 Mise à jour automatique silencieuse
- **Tâche planifiée Windows `VencordEX Update`** créée par l'installeur (toutes les 10 minutes, privilèges élevés) : télécharge et remplace `VencordEX.exe` et `VencordEXSettings.exe` sans fenêtre ni UAC.
- **Vérification à chaque lancement** (`--update --if-stale 60`) via la redirection `releases/latest` de GitHub (sans limite d'API), avec repli sur l'API pour récupérer l'URL et l'empreinte SHA-256 de l'asset.
- **Téléchargement vérifié** : taille minimale, en-tête PE `MZ`, empreinte SHA-256 du digest GitHub si présent, écriture atomique et verrou anti-concurrence.
- **Relais `--apply-update`** : le nouveau binaire attend la fin de l'ancien processus puis remplace les exécutables avec nouvelles tentatives ; le Centre de Contrôle conserve le bouton manuel et relance le Centre de Contrôle après remplacement.
- **Installeur** : case « Mettre à jour VencordEX automatiquement » (cochée par défaut), fermeture des instances VencordEX en cours avant réinstallation, entrée de désinstallation mise à jour (16 Mo) ; la désinstallation supprime la tâche planifiée et les fichiers de mise à jour.

### ♻️ Réécriture en Rust
- **Lanceur, centre de contrôle, service et installeur réécrits en Rust** (egui/eframe) : binaires natifs `VencordEX.exe`, `VencordEXSettings.exe` et `VencordEX-Setup.exe`, sans dépendance au runtime .NET.
- **Interface repensée** (préchargeur, dialogue de mise à jour, Centre de Contrôle, assistant d'installation) : surfaces graphite, typographie Segoe UI, icônes filaires, textes sans emoji ni slogans.
- **Mode service silencieux `--service`** : vérifie et réapplique le patch Vencord sans interface puis lance Discord ; les scripts `auto-patcher/` délèguent à ce mode.
- **Correctifs** : le patch différé ne relance plus Discord quand la session est déjà ouverte, téléchargement atomique de `VencordInstallerCli`, restauration ZIP protégée contre les chemins `..`, icône des raccourcis corrigée.
- **Compilation** : `cargo build --release -p vencordex` puis `cargo build --release -p vencordex-setup` (voir README).

---

## [1.1.2] - 2026-11-13

### ✨ Ajouté & Amélioré
- **Bouton Direct « ⚡ Patcher » dans le Centre de Contrôle** :
  - Ajout d'une action directe pour injecter ou réinjecter Vencord en 1 clic directement depuis le Centre de Contrôle (`VencordEXSettings.exe`), sans avoir à quitter ou passer par le lanceur.
  - Rafraîchissement dynamique immédiat de l'état du patch (`✓ ACTIF`) et journalisation claire dans la console.
- **Auto-Patching Pré-Lancement Garanti** :
  - Le bouton « 🎮 Lancer » du Centre de Contrôle vérifie désormais si Discord est patché avant le démarrage et applique automatiquement l'injection Vencord si nécessaire, empêchant tout lancement non patché.
- **Prise en Charge du Démarrage Windows (Registre `HKCU Run`)** :
  - L'association des raccourcis configure désormais également la clé `HKCU:\Software\Microsoft\Windows\CurrentVersion\Run\Discord` pour pointer vers `VencordEX.exe`. Discord est ainsi vérifié et auto-patché même lorsqu'il se lance au démarrage de Windows après une mise à jour nocturne silencieuse de Discord.
  - Restauration propre de l'appel d'origine (`Update.exe --processStart Discord.exe`) lors du dépatchage des raccourcis ou de la désinstallation.
- **Clarification de l'Interface** :
  - Renommage du bouton ambigu « Patcher (Auto) » dans la section « RACCOURCIS DISCORD » en « Lier raccourcis » pour lever toute confusion entre l'association des raccourcis Windows et le patch des fichiers de Discord.

---

## [1.1.1] - 2026-09-11

### 🛡️ Corrigé & Blindage de Résilience
- **Résolution Définitive des Blocages de Mise à Jour Discord (Panic Rust `EnvironmentNotInitialized`)** :
  - **Protection Runtime dans Electron (`patcher.ts` / `patcher.js`)** : Détection et création systématique du marqueur `.first-run` dans `%APPDATA%\discord\<version>` dès le chargement du patch Vencord, avant l'initialisation du bundle Discord. Supprime tout risque de crash quel que soit le point d'entrée (raccourci, démarrage Windows, redémarrage automatique Squirrel ou lanceur tiers).
  - **Garantie Pré-Redémarrage (`persistAfterDiscordUpdates.ts`)** : Génération immédiate de `.first-run` dès la détection d'une nouvelle version hôte `app-1.0.xxxx` lors de l'événement `before-quit`.
  - **Détection Exhaustive Multi-Canaux (`MainWindow.xaml.cs`)** : Balayage et sécurisation de toutes les versions de Discord (`Discord`, `DiscordCanary`, `DiscordPTB`, `DiscordDevelopment`) dans `EnsureDiscordFirstRunMarker()`.
  - **Auto-Réparation des Patchs Altérés** : Détection intelligente des fichiers `app.asar` corrompus, incomplets ou à 0 octet et réinjection silencieuse automatique.
  - **Mise à Jour des Binaires Déployés** : Remplacement des exécutables dans `C:\Program Files\VencordEX\` et `%APPDATA%\Vencord\` vers la v1.1.1.

---

## [1.1.0] - 2026-09-03

### ✨ Ajouté
- **Système de mise à jour automatique GitHub** :
  - Détection automatique et manuelle des nouvelles versions publiées sur le dépôt GitHub [t12lve/VencordEX](https://github.com/t12lve/VencordEX/releases).
  - Intégration dans le Centre de Contrôle (`VencordEXSettings.exe`) avec badge de version en temps réel (`v1.1.0`), bouton d'état « Vérifier MàJ » / « ⚡ MàJ vX.X.X » et journal d'activité.
  - Téléchargement sécurisé du nouvel exécutable depuis les assets de release GitHub.
  - Remplacement automatique à chaud (self-update) avec script relais asynchrone gérant la fermeture, le remplacement de `VencordEX.exe` et `VencordEXSettings.exe`, puis la relance automatique.
  - Gestion automatique des droits d'élévation UAC (`runas`) si VencordEX est installé dans `C:\Program Files\VencordEX`.

### 🛡️ Corrigé
- **Correctif critique de démarrage Discord (Crash Rust `EnvironmentNotInitialized`)** :
  - Résolution du blocage survenu lors de la mise à jour de Discord vers la version **1.0.9256** où Discord crashait silencieusement après l'application du patch.
  - Ajout de la routine `EnsureDiscordFirstRunMarker()` générant automatiquement le fichier `.first-run` dans `%APPDATA%\discord\<version>`, empêchant le panic interne de l'updater Rust de Discord (`discord_common\rust\napi\src\class.rs`).
  - Amélioration de la méthode `LaunchDiscord()` pour prioriser le point d'entrée officiel `Update.exe --processStart Discord.exe` assurant une initialisation complète du runtime Squirrel, avec fallback sur l'exécutable direct.
  - Sécurisation équivalente intégrée dans le script de secours [launch-discord.ps1](file:///f:/DBXSSD/Dropbox/FOUTOIR/vibecoding/vencordEX/Vencord/auto-patcher/launch-discord.ps1).

---

## [1.0.0] - 2026-08-30

### 🚀 Version Initiale (Suite VencordEX)
- **Lanceur Autonome & Auto-Patch** :
  - Détection automatique des mises à jour de Discord créant de nouveaux répertoires `app-1.0.xxxx`.
  - Injection silencieuse et instantanée de Vencord via `VencordInstallerCli.exe` en arrière-plan.
  - Démarrage instantané (< 20 ms) et arrêt immédiat du processus lorsque Discord est déjà patché.
- **Préchargeur Fluide (Motion Preloader)** :
  - Interface WPF moderne sombre/glassmorphism avec dégradé Discord (#5865F2 vers #10B981).
  - Compteur textuel dynamique `00%` à `100%` et barre de progression animée.
- **Dialogue Intelligent de Conflit** :
  - Prise en charge des situations où Discord est déjà ouvert lors d'une détection de mise à jour (évite de couper un appel vocal en cours).
  - Choix entre redémarrage immédiat ou application différée au prochain lancement.
- **Centre de Contrôle Dédié (`VencordEXSettings.exe` / `--manager`)** :
  - Bento Grid affichant en temps réel la version de Discord, le statut Vencord, OpenAsar et la protection des raccourcis.
  - Gestion en 1 clic des raccourcis Windows (Menu Démarrer, dossier `Discord Inc`, Barre des tâches, Bureau).
  - Gestionnaire OpenAsar (installation / désinstallation en 1 clic).
  - Module de sauvegarde & restauration des préférences, plugins configurés et thèmes dans des archives ZIP horodatées.
  - Option de restauration Discord originale (nettoyage complet des patchs).
- **Installeur Windows Complet (`VencordEX-Setup.exe`)** :
  - Installation propre dans `C:\Program Files\VencordEX`.
  - Enregistrement dans « Applications et fonctionnalités » de Windows avec désinstallation automatisée.
- **Documentation & Portail Web** :
  - Guide interactif `Mode-Operatoire.html` avec simulateur d'animations.
  - Déploiement GitHub Pages sur [t12lve.github.io/VencordEX](https://t12lve.github.io/VencordEX/).
