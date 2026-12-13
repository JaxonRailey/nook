# Risoluzione dei problemi

Primo posto dove guardare: **Impostazioni → Motore → "Registro del motore"**. Mostra le ultime 400 righe di `llama-server`. Quando il caricamento fallisce, l'ultima parte del log compare anche come messaggio d'errore.

## Il modello non si carica

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| Errore subito, nel log `failed to load model` o `out of memory` | Modello troppo grande per RAM/VRAM | Scegli una versione più piccola (quantizzazione più bassa) o riduci il contesto in Impostazioni → Motore. Nella ricerca le versioni "Troppo pesante" non sono adatte al PC |
| `error: ... address already in use` | La porta scelta è occupata | Cambia porta in Impostazioni → Server API, o chiudi il programma che la usa |
| `engine not installed` | Motore mancante | Impostazioni → Motore → "Installa ora" |
| Il caricamento dura molto | Modello grande su disco lento | Attendi: lo stato "Caricamento modello…" resta finché `/health` non risponde |
| Il motore va in crash all'avvio con una GPU | Variante sbagliata o driver | Prova un'altra variante in Impostazioni → Motore (CPU è la più compatibile), poi "Aggiorna motore" |
| `unknown pre-tokenizer type: '…'` o `unknown model architecture` | Modello recente, più nuovo del llama.cpp installato | Impostazioni → Motore → "Aggiorna motore" (scarica l'ultima release). Se l'errore resta, la release più recente non supporta ancora il modello: attendi il supporto upstream |

### Il modello con immagini non si carica

Errore tipico nel log: `mtmd_init_from_file: error … unable to find tensor …` seguito da `failed to load multimodal model`. Il file del proiettore di visione (`*mmproj*.gguf`) non è compatibile con la versione di llama.cpp installata (convertito con una versione diversa, o non è il proiettore giusto per quel modello).

- L'app, in questo caso, **ricarica automaticamente il modello senza visione** (riga `[app] vision projector is incompatible…` nel log): la chat funziona solo con testo.
- Per avere le immagini: aggiorna il motore (Impostazioni → Motore → "Aggiorna motore"), oppure usa un altro proiettore dello stesso repo (cancella il `mmproj` presente nella cartella del modello e scaricane un altro).

## Chat

| Sintomo | Cosa fare |
| --- | --- |
| "Scegli un modello per iniziare" | Nessun modello caricato: scegline uno dal menu in alto o dal riquadro; se non ne hai, usa "Cerca modelli" |
| Risposte che si interrompono | Contesto pieno o `max_tokens` basso: aumenta il contesto (Motore) o azzera il limite nei parametri |
| Il ragionamento non compare / non si può spegnere | Dipende dal template del modello: le opzioni compaiono solo se il modello le supporta |
| Non si possono allegare immagini | Il modello non ha il proiettore di visione (o non è stato caricato, vedi sopra) |

## Download

- I download riprendono da dove si erano fermati: se sono in pausa o in errore, usa "Riprendi".
- Un modello "gated" (con accesso limitato) può richiedere l'accettazione dei termini sul sito di Hugging Face; l'app non gestisce account.
- Il file `.part` rimane finché il download non finisce o viene rimosso dalla lista.
- Se mancano spazio o permessi nella cartella dei modelli, l'errore compare nella riga del download.

## Server API

| Sintomo | Cosa fare |
| --- | --- |
| Un altro programma non si collega | Controlla che "Server API attivo" sia acceso, che un modello sia caricato e che porta e chiave coincidano. Le modifiche si applicano al prossimo caricamento del modello |
| Non si collega dalla rete locale | Attiva "Consenti l'accesso dalla rete locale" e consenti il firewall di Windows; usa l'IP del PC, non `localhost` |
| `401 Unauthorized` | Manca (o è sbagliata) l'intestazione `Authorization: Bearer <chiave>`. La chiave è in Impostazioni → Server API (è sempre obbligatoria: dopo l'aggiornamento i programmi che prima non la inviavano vanno configurati) |
| `checksum mismatch` / "no checksum" durante l'installazione del motore o della dettatura | Il file scaricato non corrisponde al SHA-256 pubblicato da GitHub (o la release non ne ha uno): ritenta; se persiste, la release è incompleta o il download è alterato da un proxy |
| `/v1/embeddings` risponde con un errore | Il modello caricato è di testo: carica un modello di embedding (Nook lo riconosce da solo e abilita l'endpoint) |
| Con un modello di embedding la chat non risponde | È normale: in quella modalità `llama-server` non genera testo. Carica un modello di testo per chattare |

Dettagli in [server-api.md](server-api.md).

## Dettatura

- La prima volta scarica circa 200 MB (programma e modello vocale): serve connessione.
- Se il microfono non parte, controlla i permessi di Windows per le app desktop e il dispositivo predefinito.
- Registrazione limitata a 120 secondi.

## Aggiornamenti

- "Controllo non riuscito": `latest.json` non è raggiungibile (manca la connessione, o la release su GitHub non contiene `latest.json`; vedi [sviluppo-e-rilascio.md](sviluppo-e-rilascio.md#segnaposto-da-sostituire)).
- Un aggiornamento firmato con una chiave diversa da quella incorporata viene rifiutato.

## Ripristino

| Obiettivo | Come |
| --- | --- |
| Tornare alle impostazioni di default | Chiudi l'app ed elimina `settings.json` (percorso in Impostazioni → Archiviazione) |
| Cancellare la cronologia | Impostazioni → Archiviazione → "Elimina tutte", oppure elimina la cartella `chats\` |
| Reinstallare il motore | Elimina la cartella `engine\` e usa "Installa ora" nelle impostazioni |
| Liberare spazio | Elimina i modelli dalla libreria (scheda "Scaricati") |
| Ripartire da zero | Chiudi l'app ed elimina l'intera cartella `%LOCALAPPDATA%\app.llmlocal.desktop\` |

Se un processo `llama-server.exe` risulta ancora attivo dopo aver chiuso l'app, è un'anomalia: dovrebbe terminare con l'app (job object di Windows). Terminalo da Gestione attività e segnala il caso.
