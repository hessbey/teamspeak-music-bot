<div align="center">

# TeamSpeak Music Bot

**Un bot musical auto-hébergé pour TeamSpeak 6 et TeamSpeak 3 : il joue YouTube, Spotify et Apple
Music dans votre canal, avec un tableau de bord web en pixel art, des playlists, des statistiques
d'écoute et un blind test.**

[![CI](https://github.com/hessbey/teamspeak-music-bot/actions/workflows/ci.yml/badge.svg)](https://github.com/hessbey/teamspeak-music-bot/actions/workflows/ci.yml)
[![Dernière version](https://img.shields.io/github/v/release/hessbey/teamspeak-music-bot?label=version)](https://github.com/hessbey/teamspeak-music-bot/releases/latest)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-green)](LICENSE)
[![Image Docker](https://img.shields.io/badge/ghcr.io-teamspeak--music--bot-2496ed?logo=docker&logoColor=white)](https://github.com/hessbey/teamspeak-music-bot/pkgs/container/teamspeak-music-bot)
![TeamSpeak 6 | 3](https://img.shields.io/badge/TeamSpeak-6%20%7C%203-2580c3)

[English](README.md) · **Français**

[Installation](#installation) · [Commandes](#commandes) · [Langue](#langue) · [Mise à jour](#mise-à-jour) · [Documentation](#documentation) · [Site web](https://hessbey.github.io/teamspeak-music-bot/)

<img src="docs/images/screenshot-music.jpg" alt="Tableau de bord web de TeamSpeak Music Bot : titre en cours de lecture" width="100%">

</div>

Un lien YouTube, Spotify ou Apple Music dans le chat TeamSpeak, et le bot le joue dans votre
canal. On le pilote depuis le chat ou depuis un tableau de bord web, où chacun se connecte avec un
code que le bot lui envoie dans TeamSpeak. Il tourne sur votre propre machine à partir d'une image
Docker, et tout se règle depuis le tableau de bord. Son pseudo par défaut est WEJDENE ; il se
change dans les réglages.

## Fonctionnalités

- **TeamSpeak 6 et TeamSpeak 3** : il se connecte comme un client normal, sans plugin sur le serveur.
- **Sources** : YouTube, YouTube Music, Spotify, Apple Music, SoundCloud et tout ce que lit
  [yt-dlp](https://github.com/yt-dlp/yt-dlp) ; titres, albums et playlists.
- **Lecture** : file d'attente, enchaînement sans blanc, volume, mélange, répétition, égalisation du volume en option.
- **Paroles en karaoké** : la ligne chantée suit la musique ; un clic sur une ligne y déplace la lecture.
- **Bibliothèque** : playlists YouTube, Spotify, Apple Music et SoundCloud à rejouer en un clic.
- **Statistiques** : titres les plus joués, activité par jour et par heure, classement des membres.
- **Blind test** : quiz musical sur les playlists de la bibliothèque, réponses tapées sur le site, classement permanent.
- **Tableau de bord en pixel art** : connexion par un code reçu dans TeamSpeak ; le mot de passe reste l'accès administrateur.
- **Automatismes** : pause quand le canal est vide, arrêt après un délai, retour au canal de départ.
- **Discret si besoin** : sans messages dans le chat public, le bot répond en privé.
- **Thème de Noël** : décor de saison facultatif pour tout le tableau de bord.
- **Anglais et français** : le bot et le tableau de bord parlent les deux langues ; chaque visiteur choisit EN ou FR en haut de la page.
- **Auto-hébergé** : image Docker toute prête, sans compte ni clé d'API, sous licence MIT.

## Prérequis

- Une machine allumée en permanence : NAS, mini-PC, Raspberry Pi 4/5 en 64 bits, ou serveur.
- [Docker](https://docs.docker.com/get-docker/) avec Docker Compose v2 (commande
  `docker compose`) et [Git](https://git-scm.com/downloads). Sur certains NAS, les commandes
  `docker` se lancent avec `sudo`.
- Un serveur TeamSpeak 3 ou TeamSpeak 6 que le bot peut rejoindre.

> [!TIP]
> YouTube bloque souvent les serveurs loués (VPS). Le bot fonctionne mieux sur une machine
> installée à domicile (NAS, mini-PC). Si le bot affiche « YouTube refuse ce serveur » ou parle de
> l'option `tools.proxy`, voir
> [YouTube blocks the bot](docs/troubleshooting.md#youtube-blocks-the-bot) (en anglais : option
> proxy `tools.proxy`, cookies, repli SoundCloud).

> [!WARNING]
> Le `docker-compose.yml` par défaut publie le port 8080 sur toutes les interfaces, et les ports
> publiés par Docker contournent les pare-feu comme ufw. Sur une machine joignable depuis
> Internet, restreindre le port avant le premier démarrage : voir
> [Restricting the published port](docs/deployment.md#restricting-the-published-port) (en anglais).

## Installation

**1. Lancer le bot**

```bash
git clone https://github.com/hessbey/teamspeak-music-bot.git
cd teamspeak-music-bot
docker compose up -d
```

L'image toute prête (`ghcr.io/hessbey/teamspeak-music-bot`, Linux x86-64) est téléchargée : rien à compiler.
Sur une machine ARM (Raspberry Pi, beaucoup de NAS), la construire à partir du code source avec
`docker compose up -d --build` (10 à 30 minutes la première fois, plus sur une machine lente).

**2. Récupérer le mot de passe du tableau de bord**

Patienter une à deux minutes après le démarrage (le conteneur met d'abord yt-dlp à jour), puis :

```bash
docker compose logs teamspeak-music-bot | grep "Initial dashboard password"
```

Il est aussi lisible avec `sudo cat data/dashboard-initial-password.txt` tant qu'il n'a pas été
changé.

**3. Connecter le bot à TeamSpeak**

Ouvrir `http://<ip-de-la-machine>:8080` depuis le réseau local de la machine, ou via Tailscale
ou un VPN : depuis une autre adresse, la page affiche « Accès refusé depuis cette adresse ». Sur
un serveur distant, passer par un tunnel SSH (`ssh -L 8080:localhost:8080 <serveur>`, puis ouvrir
`http://localhost:8080`) ; voir [Deployment and security](docs/deployment.md) (en anglais).

Se connecter (le tableau de bord s'affiche en anglais par défaut : le bouton **FR** en haut le
passe en français), puis dans **Réglages** :

- **Serveur TeamSpeak** : adresse du serveur (et son mot de passe s'il en a un), et si besoin le
  canal à rejoindre ;
- **Mot de passe** : remplacer le mot de passe initial ;
- **Chat et commandes › Langue du bot** : choisir « Français » pour que le bot réponde en
  français dans TeamSpeak (une installation antérieure à ce réglage reste en français).

Le bot rejoint le serveur dès l'enregistrement, dans le canal par défaut (ou celui indiqué dans
**Canal à rejoindre**). Rejoindre ce canal, puis écrire dans son chat :

```
!play https://www.youtube.com/watch?v=dQw4w9WgXcQ
```

**4. Choisir les administrateurs**

Par défaut, tout utilisateur TeamSpeak peut utiliser toutes les commandes du chat. Chaque
administrateur envoie `!uid` au bot, puis ses identifiants sont ajoutés dans
**Réglages › Chat et commandes › Administrateurs**. Détails :
[Administrators](docs/configuration.md#administrators) (en anglais).

## Commandes

À écrire dans le chat du canal du bot, ou en message privé au bot (le `!` y est facultatif et un
lien seul est joué directement). Les commandes qui agissent sur la musique demandent d'être dans
le canal du bot.

| Commande | Effet |
|---|---|
| `!play <lien ou recherche>` | Joue, ou ajoute à la file |
| `!live <lien>` · `!livestop` | Lance ou arrête une [vidéo YouTube, Twitch, Kick ou TikTok dans TS6](docs/video.md) (expérimental, à activer) |
| `!skip` | Passe au titre suivant |
| `!dislike` · `!jaimepas` | Retire le titre en cours de la playlist enregistrée d'où il vient, et le passe |
| `!pause` · `!resume` | Met en pause · reprend |
| `!queue` · `!np` | Affiche la file · le titre en cours |
| `!volume [0-100]` | Affiche ou règle le volume (réservé aux administrateurs s'il y en a) |
| `!playlist <n° ou nom>` | Ajoute une playlist enregistrée à la file |
| `!login` · `!connexion` | Envoie un code de connexion au tableau de bord (en message privé uniquement) |
| `!help` | Liste des commandes |

Toutes les commandes, leurs alias français (`!joue`, `!suivant`, `!aide`…) et les règles d'accès :
[docs/commands.md](docs/commands.md) (en anglais).

### Activer les lives vidéo sur TeamSpeak 6

Dans **Vidéo → Réglages avancés**, les administrateurs peuvent activer **SponsorBlock**
pour les vidéos YouTube et le **filtre expérimental Twitch** pour les directs.
Les deux options sont désactivées par défaut et s’appliquent au prochain lancement.
SponsorBlock saute les passages signalés par la communauté pour tout le salon.
Le filtre Twitch laisse passer les pubs si aucun segment de remplacement ne correspond.
Voir [le fonctionnement et les limites des filtres](docs/video.md#optional-filters).

**Pour un essai à côté du bot habituel**, utilise le fichier Compose de test. Il crée
une identité séparée nommée `WEJDENE-Test`, sans tableau de bord, avec le préfixe `?`.
Le dossier `deploy/video-test` est réservé à cette instance. Si l'archive contient déjà
`deploy/video-test/config.toml`, modifie-le directement. Sinon, copie
`deploy/video-test.example.toml` à cet emplacement en créant le dossier si nécessaire.

Renseigne l'adresse du serveur TeamSpeak, le nom du canal, ton UID TeamSpeak et l'IPv4
du bot joignable par les spectateurs. Les ports UDP 50000 à 50031 doivent être disponibles
sur la machine du bot. Lance ces commandes depuis la racine du projet.

```sh
docker compose -f compose.video-test.yml up -d --build
docker compose -f compose.video-test.yml logs -f
```

Rejoins le canal dans TS6. Si tu dois récupérer ton UID, écris `?uid`, reporte la valeur
dans `admins` puis lance `docker compose -f compose.video-test.yml restart`. Tape
`?live` suivi d'un lien YouTube, Twitch, Kick ou TikTok et ouvre le partage de WEJDENE-Test.
Utilise `?livestop` pour arrêter le live, puis `docker compose -f compose.video-test.yml down`
pour retirer le conteneur de test. Le dossier de test reste sur la machine.

**Pour activer la vidéo sur le bot habituel**

Dans l'onglet **Vidéo**, clique sur **Activer la vidéo** une seule fois. Cette autorisation
vaut pour le tableau de bord et le chat. Pour choisir l'adresse du bot, ouvre **Réglages
avancés** avec le mot de passe du tableau de bord ou un compte TeamSpeak administrateur.
Les changements enregistrés s'appliquent au prochain live. Désactiver la vidéo coupe le live
en cours. **Rétablir la qualité automatique** conserve les réglages réseau et les limites
d'accès. Clique sur **Enregistrer** pour confirmer.

- Sur ton réseau local, sélectionne **IPv4 manuelle** et indique l'adresse locale de
  l'ordinateur qui héberge le bot.
- Pour des spectateurs sur Internet, **Détecter mon IPv4 publique** interroge ipify au
  début de chaque live. Si l'adresse d'entrée est différente, renseigne-la manuellement.
  Vérifie les règles du pare-feu et la redirection des ports sur le routeur.
- Le mode **Interfaces de la machine** convient à un hôte directement joignable.

Avec Docker, ajoute les ports du live dans `docker-compose.override.yml` en conservant
tes éventuelles autres options.

```yaml
services:
  teamspeak-music-bot:
    ports:
      - "50000-50031:50000-50031/udp"
```

Lance `docker compose up -d --build` pour utiliser le code local.
Sur Linux avec un GPU Intel, le fichier [compose.video-intel.yml](compose.video-intel.yml)
publie déjà cette plage UDP et donne au bot accès au GPU. Pour une nouvelle installation,
lance `docker compose -f docker-compose.yml -f compose.video-intel.yml up -d --build`.
Si tu as déjà un fichier de surcharge, intègre les options du fichier Intel à celui-ci
en conservant tes autres réglages. Le pilote Intel est installé dans l'image Docker.

WebRTC choisit un premier port au hasard dans cette plage, puis en essaie d'autres si nécessaire.
Sur Internet, les spectateurs
doivent pouvoir joindre ces ports UDP sur l'adresse annoncée. Le partage est direct (P2P).
Les spectateurs voient cette adresse. Prévois environ 5 Mbit/s par spectateur en 1080p30
ou 8 Mbit/s en 1080p60, auxquels s'ajoutent le son et les données de transport.
La cadence automatique reprend celle de la source au démarrage, jusqu'à 60 images/s.
Si elle est inconnue, le bot utilise 30 images/s. Une valeur manuelle fixe un plafond.
Pour enlever une ancienne limite à 30 images/s, choisis **Automatique** dans l'onglet
**Vidéo** et enregistre. Chaque spectateur suit le même direct, avec un décalage possible
selon sa connexion et la mémoire tampon de son lecteur. Le mode automatique des codecs
choisit H.264 ou VP8 selon le lecteur. L'onglet affiche le nombre de spectateurs, l'encodeur
et le débit cible. La mention VAAPI indique que le GPU est utilisé pour l'encodage.

Colle un lien YouTube, Twitch, Kick ou TikTok dans l'onglet **Vidéo** et clique sur **Lancer le live**.
Kick accepte les directs, rediffusions et clips. Pour TikTok, utilise le lien d'une vidéo
ou d'un direct (`@compte/live`). Si un lien court expire ou redirige vers l'accueil,
copie l'adresse complète de la vidéo. Les profils, albums photo et playlists sont exclus.
Tu peux aussi taper `!live` suivi du lien dans le canal du bot. Ouvre le partage du bot
pour démarrer la lecture. La musique reste en pause pendant le live. Tape `!livestop` pour
arrêter. Par défaut, le live s'arrête après 90 secondes sans spectateur et accepte huit
spectateurs du canal. Ces deux valeurs sont réglables. Si la liste des administrateurs est vide,
tout le canal peut lancer et arrêter un live. Utilise uniquement des contenus dont la diffusion
est autorisée. [Détails et dépannage](docs/video.md) (en anglais).

**Statistiques → Vidéo** indique les lives lancés et regardés, leur durée, le nombre de
spectateurs distincts et la répartition par plateforme. Le bot estime le temps de visionnage
à partir des images envoyées. Il enregistre le bilan à la fin du live, à partir d'une seconde
de visionnage. Une reconnexion avec la même identité compte pour une seule vue du live.
Le compte à mot de passe partagé ne donne aucun crédit individuel pour le lancement.
L'historique local contient les pseudos et identités TeamSpeak, sans les liens vidéo.
La remise à zéro des statistiques concerne la musique et la vidéo.

## Langue

Le bot et le tableau de bord sont en anglais par défaut et parlent aussi français.

- **Bot** : **Réglages › Chat et commandes › Langue du bot** (**Settings › Chat and commands ›
  Bot language** tant que le tableau de bord est en anglais) choisit la langue de ses réponses et
  annonces dans TeamSpeak (ou `bot.language` dans `config.toml`). Les commandes fonctionnent dans
  les deux langues.
- **Tableau de bord** : chaque visiteur passe de EN à FR avec le bouton en haut de la page ; le
  choix est gardé dans son navigateur. Sans choix, le tableau de bord suit la langue du bot.
- **Installations existantes** : une installation qui a déjà tourné avant ce réglage (un
  `config.toml`, ou un `settings.json` ou `identity.json` dans son dossier de données) reste en
  français ; une nouvelle installation démarre en anglais.

Détails : [Language](docs/configuration.md#language) (en anglais).

## Mise à jour

```bash
git pull
docker compose pull
docker compose up -d
```

Le dossier `data/` est conservé. Sur une machine ARM, ou pour construire l'image à partir du code
source : `git pull` puis `docker compose up -d --build` (`docker compose pull` ne récupère que
l'image x86-64).

## Documentation

La documentation détaillée est en anglais, dans [`docs/`](docs), et aussi en ligne sur le
[site du projet](https://hessbey.github.io/teamspeak-music-bot/) :

- [Chat commands](docs/commands.md) : toutes les commandes et leurs alias, et qui peut les utiliser.
- [Dashboard](docs/dashboard.md) : connexion, droits, playlists, statistiques, temps d'écoute, thème de Noël.
- [Blind test](docs/blind-test.md) : lancer une partie, réponses, points et tableau d'honneur.
- [Configuration](docs/configuration.md) : dossier de données, administrateurs, permissions TeamSpeak, langue, variables d'environnement, fichier de configuration.
- [Deployment and security](docs/deployment.md) : sécurité, publication du port, reverse proxy, installation sans Docker, systemd.
- [Where the music comes from](docs/music-sources.md) : YouTube, Spotify, Apple Music, SoundCloud, paroles, avertissement.
- [Troubleshooting](docs/troubleshooting.md) : YouTube qui bloque le bot et autres problèmes courants.

## Contribuer

Les contributions sont les bienvenues : voir [CONTRIBUTING.md](CONTRIBUTING.md) (en anglais), qui
décrit aussi l'organisation du code et les vérifications. Les changements notables sont listés
dans [CHANGELOG.md](CHANGELOG.md).

## Sécurité

Pour signaler une faille, voir [SECURITY.md](SECURITY.md) (en anglais). Protection du tableau de
bord et exposition sans risque : [Deployment and security](docs/deployment.md).

## Licence et logiciels tiers

Le projet est publié sous [licence MIT](LICENSE), sauf :

- les crates [`tsproto` et `tsproto-types`](patches) du projet
  [tsclientlib](https://github.com/ReSpeak/tsclientlib), copiées dans le dépôt, qui gardent leur
  licence d'origine (MIT ou Apache-2.0, voir [`patches/`](patches)) ;
- les polices du tableau de bord (Jersey 10, Jersey 20, Jersey 25), sous licence SIL Open Font
  License, voir [`dashboard/public/fonts/`](dashboard/public/fonts).

Voir [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) pour les bibliothèques et outils utilisés
par le bot.
