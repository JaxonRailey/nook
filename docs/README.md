# Documentazione di Nook

Documentazione tecnica e operativa del sistema. Per capire a cosa serve il progetto parti dal [README](../README.md) nella radice.

## Indice

| Documento | A chi serve | Contenuto |
| --- | --- | --- |
| [architettura.md](architettura.md) | chi sviluppa | Componenti, flussi principali (avvio, caricamento modello, chat, download), scelte di progetto |
| [backend.md](backend.md) | chi sviluppa | Moduli Rust, elenco dei comandi Tauri, eventi verso l'interfaccia |
| [frontend.md](frontend.md) | chi sviluppa | Struttura di `src/`, stato globale, chat e streaming, internazionalizzazione, modalità demo |
| [dati-e-configurazione.md](dati-e-configurazione.md) | chi sviluppa e chi gestisce | Cartelle su disco, campi di `settings.json`, formato dei file di chat |
| [server-api.md](server-api.md) | chi usa l'API | Endpoint, chiave, rete locale, esempi, comportamento con l'API disattivata |
| [sviluppo-e-rilascio.md](sviluppo-e-rilascio.md) | chi sviluppa e rilascia | Ambiente, comandi, build, firma, aggiornamenti, segnaposto da sostituire |
| [risoluzione-problemi.md](risoluzione-problemi.md) | tutti | Errori frequenti, log, ripristino |

## Mantenere la documentazione aggiornata

La documentazione descrive il codice com'è, non com'era. Ogni modifica che cambia uno dei punti sotto richiede l'aggiornamento del documento indicato, **nello stesso intervento**:

| Se cambi… | Aggiorna… |
| --- | --- |
| un comando Tauri o un evento (`src-tauri/src/lib.rs`) | [backend.md](backend.md) |
| un modulo Rust, il flusso del motore, i download, la ricerca | [backend.md](backend.md) e, se cambia un flusso, [architettura.md](architettura.md) |
| una vista, lo stato globale, la chat, le stringhe | [frontend.md](frontend.md) |
| un campo di `Settings`, una cartella su disco, il formato delle chat | [dati-e-configurazione.md](dati-e-configurazione.md) |
| il comportamento del server HTTP o dell'opzione "Server API attivo" | [server-api.md](server-api.md) |
| versioni, comandi di build, firma, endpoint di aggiornamento, nome del progetto | [sviluppo-e-rilascio.md](sviluppo-e-rilascio.md) |
| un messaggio d'errore o una soluzione nota | [risoluzione-problemi.md](risoluzione-problemi.md) |
| una funzione visibile all'utente | tabella "Cosa fa" del [README](../README.md) |

Regole di stile: italiano, frasi brevi, percorsi dei file in `monospace` e collegati quando utile; niente informazioni duplicate tra documenti (si rimanda con un link).
