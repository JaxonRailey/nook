# Nook (con la N maiuscola; minuscolo solo nei nomi tecnici)

App desktop Windows (Tauri 2: backend Rust + interfaccia Svelte 5) per cercare, scaricare, usare ed esporre via API modelli LLM in locale. Panoramica in `README.md`, documentazione tecnica in `docs/`.

## Regola: tieni la documentazione aggiornata

Ogni modifica al codice che cambia comportamento, comandi, impostazioni, flussi, cartelle su disco, build o rilascio deve aggiornare **nello stesso intervento** il documento corrispondente. La tabella "cosa aggiornare" è in `docs/README.md` (sezione "Mantenere la documentazione aggiornata"). In breve:

- comandi/eventi Tauri, moduli Rust → `docs/backend.md` (+ `docs/architettura.md` se cambia un flusso)
- viste, stato, chat, i18n → `docs/frontend.md`
- campi di `Settings`, cartelle dati, formato chat → `docs/dati-e-configurazione.md`
- server HTTP / opzione "Server API attivo" → `docs/server-api.md`
- build, firma, aggiornamenti, nome del progetto → `docs/sviluppo-e-rilascio.md`
- errori e rimedi → `docs/risoluzione-problemi.md`
- funzione visibile all'utente → tabella "Cosa fa" in `README.md`

La documentazione è in italiano e descrive il codice com'è adesso.

## Convenzioni

- Nuove stringhe dell'interfaccia: sempre in entrambi i dizionari (`it` e `en`) di `src/lib/i18n.ts`.
- Nuovo comando Tauri: aggiungerlo a `generate_handler!` in `src-tauri/src/lib.rs` e al mock in `src/lib/mock.ts`.
- Prima di una build: `pnpm check` (e `cargo check` in `src-tauri/` se si tocca Rust).
- Build di rilascio: servono `TAURI_SIGNING_PRIVATE_KEY` (`%USERPROFILE%\.tauri\nook.key`) e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""`.
