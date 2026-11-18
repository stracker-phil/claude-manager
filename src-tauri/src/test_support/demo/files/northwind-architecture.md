# Architecture

The web app talks to the sync service over a small JSON API; notes are stored as Markdown files.
The sync service listens on ${SYNC_PORT}; the current one is !`cat sync/.port`.
