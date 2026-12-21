# OpenCode Go Quota

App de zone de notification Windows pour suivre le quota OpenCode Go. Elle affiche les trois limites (fenêtre 5 h, semaine, mois) dans une icône en anneau, un panneau détaillé et des notifications Windows.

Elle est écrite en Rust avec le framework d'interface [Rune](https://github.com/anomalyco/rune) d'Anomaly.

## Aperçu

Panneau ouvert, avec le widget sur la barre des tâches :

![Panneau OpenCode Go](docs/panel.png)

Widget seul sur la barre des tâches, panneau fermé :

![Widget OpenCode Go sur la barre des tâches](docs/widget.png)

## Fonctionnalités

- Icône de tray en anneau coloré : vert sous le seuil d'alerte, orange au-dessus, rouge à la limite ou quand le quota est bloqué. Un badge au centre indique de quelle fenêtre il s'agit : `5H`, `S` (semaine) ou `M` (mois).
- **Widget sur la barre des tâches** (comme TraySense) : un petit affichage transparent posé sur la barre des tâches, à gauche des icônes, qui montre en clair `Go  5H 38 %  S 73 %  M 71 %` et se met à jour avec le quota. Il laisse passer les clics (on clique à travers), reste au-dessus de la barre (un thread le remet au premier plan toutes les 700 ms, car Explorer repasse devant), suit l'écran choisi et adapte la couleur du texte au thème clair/sombre de la barre. Il se masque tout seul quand la barre des tâches disparaît (jeu ou vidéo en plein écran) et revient dès qu'elle réapparaît. Activé par défaut ; activable/désactivable depuis le menu du clic droit ou la page Réglages.
- Choix des fenêtres affichées (« Fenêtres affichées ») : Fenêtre 5 h, Semaine, Mois, une seule ou plusieurs. L'icône de tray montre la plus remplie des fenêtres cochées et son badge ; le widget affiche toutes les fenêtres cochées. Réglable dans le menu du clic droit et dans la page Réglages.
- Infobulle avec les trois pourcentages utilisés.
- Panneau au clic sur l'icône : trois jauges (anneau, pourcentage, temps avant réinitialisation, sparkline), historique 24 h / 7 j.
- Page « Réglages » (bouton en haut à droite) : thème Système / Clair / Sombre, opacité du panneau (100, 90, 80 ou 70 %), position horizontale et verticale (gauche, centre, droite, haut, bas), choix de l'écran quand plusieurs sont branchés. La position s'applique tout de suite et est retenue à la prochaine ouverture.
- Menu du clic droit sur l'icône : les trois jauges en direct (pourcentage restant et réinitialisation), Ouvrir le panneau, Actualiser, cases à cocher Alertes Windows et Lancer au démarrage, sous-menus Thème, Opacité, Fenêtres affichées, Position (Horizontal / Vertical), Écran, numéro de version, Quitter. Les coches suivent les réglages du panneau dans les deux sens.
- Notifications Windows quand un seuil est franchi (80 % puis 95 % par défaut), une seule fois par fenêtre de quota.
- Réglage « Lancer au démarrage » qui écrit l'entrée `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Lecture automatique de la clé OpenCode Go, sans saisie : base `opencode.db` de Windows, puis `auth.json`, puis les distributions WSL montées sous `\\wsl.localhost`.

## Sources de données

- Endpoint : `GET https://opencode.ai/inference/go/v1/usage` avec `Authorization: Bearer <clé Go>`.
- La clé OpenCode v2 vit dans la table `credential` de `%USERPROFILE%\.local\share\opencode\opencode.db` (ligne `integration_id = 'opencode-go'`). Les anciennes versions la stockaient dans `auth.json`.
- L'app lit ces fichiers en lecture seule. Elle interroge l'API toutes les 5 minutes (ou à l'ouverture du panneau).
- Les relevés sont enregistrés dans `%LOCALAPPDATA%\opencode-go-quota\history.json` (14 jours). Les réglages vont dans `settings.json`, l'état des alertes dans `alerts.json`.

## Vérifier la clé et l'API

```powershell
C:\Users\vasil\AppData\Local\Programs\OpenCodeGoQuota\opencode-go-quota.exe --check
```

Sortie attendue :

```text
Clé trouvée : C:\Users\vasil\.local\share\opencode\opencode.db
5 h     :  12 % utilisé (reset dans 4 h 32 min)
Semaine :  63 % utilisé (reset dans 4 h 22 min)
Mois    :  66 % utilisé (reset dans 11 j 12 h)
```

## Lancer au démarrage

```powershell
opencode-go-quota.exe --set-login on
opencode-go-quota.exe --set-login off
```

Tu peux aussi basculer l'interrupteur « Lancer au démarrage » dans le panneau.

## Structure du dépôt

Le dépôt est un espace de travail Cargo à trois paquets :

- `anytaskbar/` : le widget de la barre des tâches Windows. Il gère l'overlay transparent, son placement, le contraste clair/sombre et le thread qui le maintient au-dessus d'Explorer.
- `quota-core/` : le cœur sans interface, avec l'appel à l'API d'usage (`api`) et la recherche de la clé locale (`creds`).
- La racine (`src/`) : l'application tray, qui réunit les deux paquets et l'interface Rune.

`cargo test` à la racine teste l'application. `cargo test --workspace` teste aussi les deux paquets.

## Tests de propriété (tear)

Les tests de propriété utilisent la bibliothèque [tear](https://github.com/anomalyco/tear) (`tear-pbt`). Elle est déclarée en dépendance de développement dans `Cargo.toml` à la racine et dans `anytaskbar/Cargo.toml`, sur l'étiquette GitHub `v0.4.0`. Le premier `cargo test` télécharge la dépendance depuis GitHub.

Une propriété génère des entrées variées, souvent près des bornes, vérifie une règle sur chaque entrée et réduit un échec au plus petit cas qui échoue encore. Tout passe par `cargo test` : aucun outil supplémentaire n'est nécessaire.

Règles vérifiées :

- `src/icon.rs` : `choose_window` choisit une fenêtre activée et la plus remplie, et une fenêtre `rate-limited` gagne toujours. `Severity::for_percent` classe le pourcentage utilisé et ne redescend jamais quand le pourcentage monte.
- `src/history.rs` : `History::prune` garde exactement les relevés datés du seuil de rétention ou après, dans l'ordre, et un second `prune` ne change rien. `Settings::tray_flags` rend toujours au moins une fenêtre.
- `anytaskbar/tests/props.rs` : `widget_origin` centre le widget dans la bande de la barre des tâches en bas, en haut et à gauche, à une échelle de 1 à 2, et le garde dans l'écran. La propriété sur la barre des tâches en haut a révélé un bug : la branche rendait `y` sans le diviser par l'échelle. Elle est corrigée dans `anytaskbar/src/place.rs`.

Options par variables d'environnement (syntaxe Bash depuis WSL) :

- `PBT_REPLAY=tpbt2_… cargo test …` rejoue un échec précis avec le jeton `tpbt2_…` affiché sur la ligne `Replay natively` après un échec.
- `PBT_SEED=<graine> cargo test …` relance la recherche avec la même graine.
- `PBT_MAX_RUNS=500 cargo test …` lance 500 cas par propriété. `PBT_PROFILE=nightly` en lance 1000.
- `PBT_STATS=1 cargo test <filtre> -- --nocapture` affiche le tableau des labels `collect` sur un passage réussi.
- `PBT_FAILURE_DIR=none cargo test …` empêche l'écriture dans `.tear-failures/`.

Un échec est enregistré dans `.tear-failures/` (ignoré par Git) et rejoué en premier au `cargo test` suivant. Supprime le fichier après avoir corrigé le bogue. Pour garder un bogue connu sans faire échouer la suite, ajoute `#[should_panic(expected = "Minimal counterexample")]` et `.failure_dir("none")` au test.

Exemple : lancer la propriété de placement et voir les labels.

```bash
PBT_STATS=1 cargo test -p anytaskbar --test props widget_origin_stays_inside_the_taskbar_band -- --exact --nocapture
```

Sortie (les pourcentages varient selon la graine) :

```text
    left   :  51.0% (51/100 runs, 51 hits)
    bottom :  49.0% (49/100 runs, 49 hits)
```

## Développement

Depuis WSL :

```bash
cd ~/projects/opencode-go-quota
cargo test
cargo build
cargo run -- --snap /tmp/quota.png --scene loaded --theme dark
```

Scènes de prévisualisation : `loaded`, `error`, `critical`, `settings`, `light80`. Les options `--snap`, `--tree` et `--script` viennent de Rune et rendent sans écran.

## Build Windows

### En CI (GitHub Actions)

Le dépôt `vasilvestre/opencode-go-quota` construit l'exe à chaque push sur `main` (`.github/workflows/windows.yml`, runner `windows-latest`, MSVC). L'exe utilise le CRT statique et est strippé, donc il tourne sans Visual C++ Redistributable. L'artefact `opencode-go-quota-windows-x64` contient :

- `opencode-go-quota-windows-x64.zip` : exe portable plus ce README, à décompresser et lancer.
- `opencode-go-quota-setup-<version>.exe` : installateur par utilisateur (Inno Setup, `installer/opencode-go-quota.iss`), installe dans `%LOCALAPPDATA%\Programs\OpenCodeGoQuota`, crée le raccourci du menu Démarrer et retire le lancement au démarrage à la désinstallation. Il n'est pas signé : SmartScreen affiche « Windows protected your PC », cliquer sur « More info » puis « Run anyway ».

```bash
gh run list --limit 3
gh run download -n opencode-go-quota-windows-x64
```

Un tag `v*` pousse le zip portable et l'installateur dans une release GitHub.

Le build release est en sous-système Windows GUI : lancer l'exe depuis l'Explorateur ou au démarrage n'ouvre aucune console. Les options `--check`, `--probe` et `--set-login` n'affichent leur sortie que si la sortie standard est redirigée (par exemple `opencode-go-quota.exe --check > out.txt`) ou depuis une console attachée.

### En local

```bash
~/projects/opencode-go-quota/scripts/build-windows.sh
```

Le script copie les sources dans `C:\Users\<toi>\projects\opencode-go-quota` puis lance `cargo build --release`. L'exécutable sort dans `target\release\opencode-go-quota.exe`.

### Installer pour de bon

L'exe vit dans `%LOCALAPPDATA%\Programs\OpenCodeGoQuota\opencode-go-quota.exe`. Pour remplacer l'exe installé et relancer :

```powershell
Get-Process opencode-go-quota -ErrorAction SilentlyContinue | Stop-Process -Force
Copy-Item target\release\opencode-go-quota.exe "$env:LOCALAPPDATA\Programs\OpenCodeGoQuota\opencode-go-quota.exe" -Force
Start-Process "$env:LOCALAPPDATA\Programs\OpenCodeGoQuota\opencode-go-quota.exe"
```

Le démarrage avec Windows est confié à l'entrée `Run` de `dev.vasilvestre.opencode-go-quota` (interrupteur « Lancer au démarrage » ou `--set-login on`).

Next:

```powershell
C:\Users\vasil\AppData\Local\Programs\OpenCodeGoQuota\opencode-go-quota.exe
```
