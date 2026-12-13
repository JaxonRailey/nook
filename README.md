# Nook

> **Nook**: un angolo riservato per i tuoi modelli. Dove compare e come cambiarlo: [docs/sviluppo-e-rilascio.md](docs/sviluppo-e-rilascio.md#nome-del-progetto).

**Un'app desktop per Windows che porta i modelli linguistici sul tuo PC: li cerchi, li scarichi, ci chatti e li esponi ad altri programmi. Tutto in locale, senza account e senza che i tuoi dati lascino il computer.**

## Perché esiste

Far girare un LLM in locale oggi richiede di mettere insieme pezzi separati: scaricare un motore (llama.cpp), cercare su Hugging Face il file giusto tra decine di quantizzazioni, capire quale entra davvero nella RAM o nella VRAM, lanciare un server da riga di comando e poi trovare un'interfaccia per usarlo.

Nook mette tutto in un'unica app, pensata anche per chi non è un tecnico:

- **trova il modello adatto al tuo PC**: ogni versione è valutata in base alla memoria e alla scheda video rilevate ("Ottimo", "Buono", "Al limite", "Troppo pesante");
- **installa da solo il motore** giusto per la tua macchina (CPU, Vulkan o CUDA);
- **offre una chat completa**, con ragionamento, immagini, file allegati e dettatura vocale;
- **espone un'API compatibile con OpenAI**, così altri programmi, script ed editor possono usare gli stessi modelli.

## Cosa fa

| Area | Funzioni |
| --- | --- |
| **Chat** | Risposte in streaming, blocchi "ragionamento" separati con interruttore e slider dell'effort, strumenti del modello (data e ora, calcolatrice) e ricerca web attivabili con un clic, percentuale di caricamento del modello e RAM libera, regolazione di temperatura e parametri, immagini (modelli con visione), file di testo allegati, rigenera, cronologia salvata in locale con esportazione di ogni chat in Markdown o JSON, evidenziazione della sintassi nel codice |
| **Aspetto** | Tema chiaro o scuro come il sistema, colore d'accento a scelta tra otto |
| **Lingua** | Interfaccia in italiano o inglese; di default quella del sistema operativo, modificabile in Impostazioni → Aspetto |
| **Cerca** | Ricerca dei modelli GGUF su Hugging Face con filtri (tipo: testo, immagini, audio, video; capacità, parametri, dimensione del file, contesto, quantizzazioni anche più d'una, uso, lingua, modelli sbloccati, autori affidabili), ordinamento, barra di avanzamento della ricerca, logo di chi ha creato il modello (disattivabile), scorrimento infinito e compatibilità stimata per ogni file |
| **Modelli** | Download riprendibili con pausa e velocità, libreria locale, proiettori di visione scaricati insieme al modello, caricamento e scarico con un clic |
| **Server API** | Endpoint compatibile con OpenAI (`/v1/chat/completions`, `/v1/models`, e `/v1/embeddings` con un modello di embedding), accesso opzionale dalla rete locale, chiave API, esempi pronti in cURL, JavaScript e Python |
| **Dettatura** | Riconoscimento vocale locale con whisper.cpp, scaricato al primo uso |
| **Impostazioni** | Prompt di sistema, server, motore (versione, contesto, livelli su GPU), cartelle, hardware rilevato, aggiornamenti dell'app |

## Privacy

- Le conversazioni, le impostazioni e i modelli restano sul tuo PC.
- La rete viene usata solo per: cercare e scaricare modelli da Hugging Face, scaricare il motore (llama.cpp) e il riconoscimento vocale (whisper.cpp) da GitHub, controllare gli aggiornamenti dell'app.
- Il server API ascolta di default solo su `127.0.0.1`. Per aprirlo alla rete locale va attivato esplicitamente.

## Come è fatto

L'app è costruita con [Tauri 2](https://tauri.app): un backend in **Rust** e un'interfaccia in **Svelte 5 + TypeScript**. I modelli sono eseguiti da `llama-server` di [llama.cpp](https://github.com/ggml-org/llama.cpp), avviato come processo figlio. L'interfaccia di chat parla con quel server tramite la stessa API che viene offerta agli altri programmi.

```
Interfaccia Svelte  ⇄  backend Rust (Tauri)  ⇄  llama-server (llama.cpp)
                              │                          ▲
                              ├─ Hugging Face / GitHub    └─ altri programmi (API OpenAI)
                              └─ file locali (modelli, chat, impostazioni)
```

## Sito vetrina

Il sito vetrina con il link di download è in `website/index.html` (statico, si apre direttamente nel browser). Il link di download punta all'installer copiato in `website/downloads/`: vedi [docs/sviluppo-e-rilascio.md](docs/sviluppo-e-rilascio.md#sito-vetrina).

## Requisiti

- Windows 10/11 a 64 bit (il backend usa API di Windows: job object, DXGI, registro).
- Per sviluppare: [Node.js](https://nodejs.org) con [pnpm](https://pnpm.io), la toolchain [Rust](https://rustup.rs) e gli strumenti di build di Tauri per Windows.

## Avvio rapido (sviluppo)

```bash
pnpm install
pnpm tauri dev      # app completa con backend Rust
pnpm dev            # solo interfaccia nel browser, con dati di esempio
```

Per creare l'installer firmato servono due variabili d'ambiente; i dettagli sono in [docs/sviluppo-e-rilascio.md](docs/sviluppo-e-rilascio.md).

```bash
pnpm tauri build
```

## Documentazione

Tutta la documentazione tecnica e operativa è nella cartella [docs](docs/README.md):

| Documento | Contenuto |
| --- | --- |
| [Architettura](docs/architettura.md) | Componenti, flussi principali, scelte di progetto |
| [Backend](docs/backend.md) | Moduli Rust, comandi, eventi |
| [Frontend](docs/frontend.md) | Struttura dell'interfaccia, stato, chat, internazionalizzazione |
| [Dati e configurazione](docs/dati-e-configurazione.md) | Cartelle su disco, `settings.json`, formato delle chat |
| [Server API](docs/server-api.md) | Uso dell'API da altri programmi, modalità attiva/disattiva |
| [Sviluppo e rilascio](docs/sviluppo-e-rilascio.md) | Ambiente, build, firma, aggiornamenti, segnaposto da sostituire |
| [Risoluzione dei problemi](docs/risoluzione-problemi.md) | Errori frequenti e come intervenire |

## Contribuire

Le segnalazioni e le proposte sono benvenute. Prima di aprire una pull request esegui `pnpm check` e, se tocchi il backend, `cargo check` e `cargo test` in `src-tauri/`. Ogni modifica che cambia il comportamento deve aggiornare anche la documentazione in `docs/` (vedi [docs/README.md](docs/README.md#mantenere-la-documentazione-aggiornata)) e le stringhe dell'interfaccia in entrambe le lingue (`src/lib/i18n.ts`).

## Licenza

[MIT](LICENSE). Nook scarica ed esegue [llama.cpp](https://github.com/ggml-org/llama.cpp) e [whisper.cpp](https://github.com/ggml-org/whisper.cpp), entrambi con licenza MIT; i modelli scaricati da Hugging Face hanno ciascuno la propria licenza.
