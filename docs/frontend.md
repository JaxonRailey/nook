# Frontend (Svelte 5 + TypeScript)

Codice in `src/`. Build con Vite (`pnpm build` → `dist/`, che Tauri incorpora). Svelte 5 con le *runes* (`$state`, `$derived`, `$props`).

## Struttura

```
src/
├─ main.ts               punto d'ingresso: legge la lingua dalle impostazioni, poi carica e monta App; menu contestuale
├─ App.svelte            guscio: barra laterale (chat con esportazione ed eliminazione, stato server), intestazione, vista corrente
├─ app.css               token di tema (chiaro/scuro), componenti base, classi del syntax highlight
├─ lib/
│  ├─ api.ts             call() verso Rust, on() per gli eventi, APP_NAME, rilevamento di Tauri
│  ├─ state.svelte.ts    stato globale `app`, init(), download, libreria, toast
│  ├─ chat.svelte.ts     sessione di chat, invio, streaming, salvataggio
│  ├─ types.ts           tipi condivisi con il backend (Settings, EngineStatus, Model, Chat…)
│  ├─ i18n.ts            stringhe italiane e inglesi, t(), setLang(), errText()
│  ├─ md.ts              markdown → HTML sicuro (marked + DOMPurify + highlight)
│  ├─ highlight.ts       evidenziatore di sintassi senza dipendenze
│  ├─ Code.svelte        blocco di codice evidenziato (usato in Impostazioni)
│  ├─ format.ts          formattazione di byte, parametri, contesto, date
│  ├─ update.svelte.ts   controllo e installazione degli aggiornamenti
│  ├─ voice.svelte.ts    registrazione del microfono e dettatura
│  ├─ Icon.svelte, Caps.svelte   icone e badge delle capacità
│  └─ mock.ts            dati di esempio per sviluppo nel browser
└─ views/
   ├─ Chat.svelte        conversazione, composer, parametri, schermate vuote
   ├─ Message.svelte     singolo messaggio (markdown, ragionamento, statistiche)
   ├─ ModelMenu.svelte   menu di selezione/caricamento del modello nell'intestazione
   ├─ Models.svelte      contenitore con le schede "Scaricati" e "Cerca"
   ├─ Library.svelte     modelli scaricati e download in corso
   ├─ Discover.svelte    ricerca su Hugging Face con filtri e accordion delle versioni
   ├─ Starters.svelte    primo avvio: modelli consigliati per questo PC
   ├─ Settings.svelte    impostazioni con tab-bar
   └─ UpdateDialog.svelte finestra di aggiornamento
```

## Comunicazione con il backend

- **`call<T>(comando, args)`** (`lib/api.ts`): in Tauri usa `invoke`; nel browser in sviluppo ricade su `mock.ts`; in produzione fuori da Tauri solleva un errore.
- **`on<T>(evento, handler)`**: ascolta `engine`, `download`, `voice`.
- I tipi in `lib/types.ts` devono restare allineati alle strutture Rust serializzate (`Settings`, `engine::Status`, `hf::Model`, …).

## Stato globale (`state.svelte.ts`)

L'oggetto `app` raccoglie: `view` (`chat | models | settings`), `modelsTab` (`library | discover`), `settings`, `hw`, `engine`, `library`, `downloads`, `chats`, `toast`. `init()` lo riempie prima del primo rendering e collega gli eventi. Funzioni principali: `loadModel`, `unloadModel`, `startDownload`, `fileState`, `refreshLibrary`, `showModels`, `saveSettings`, `changeLanguage` (salva subito e ricarica la finestra), `toast`.

`saveSettings()` invia `app.settings` al backend con un piccolo ritardo (debounce) per non scrivere a ogni tasto.

Le impostazioni contengono anche dati "di proprietà dell'interfaccia": `params` (campionamento) e `filters` (filtri di ricerca). Il backend li conserva senza interpretarli.

## Chat (`chat.svelte.ts`)

- `session` = `{ chat, busy }`. Ogni chat ha un UUID, titolo (primi 60 caratteri del primo messaggio), messaggi.
- `generate()` costruisce il corpo della richiesta, chiama `http://127.0.0.1:<engine.port>/v1/chat/completions` con `Authorization: Bearer <engine.key>` quando la chiave non è vuota, e legge lo stream SSE.
- Parametri inviati: `temperature`, `top_p`, `top_k`, `min_p`, `repeat_penalty`, `max_tokens` (se > 0), `seed` (se ≥ 0). Per i modelli con ragionamento: `chat_template_kwargs.enable_thinking` e/o `reasoning_effort`.
- Nel composer il pulsante "Reasoning" è sempre visibile ma attivo solo se il modello carico espone `caps.toggle`; senza supporto è disabilitato, con solo `caps.effort` (modelli che non si possono spegnere) resta acceso e bloccato. Quando il reasoning è attivo e il modello supporta `caps.effort`, accanto compare un pulsante con il livello corrente (Basso / Medio / Alto) che apre un popup con uno slider a 3 tacche ("Più veloce" ↔ "Più intelligente") che salva `params.effort`.
- Strumenti: i pulsanti a sola icona (con tooltip) "strumenti" (`params.tools`: `get_datetime`, `calculate`) e "ricerca web" (`params.web`: `web_search`, `web_fetch`) sono attivi solo se `caps.tools`. Le definizioni e l'esecuzione sono in `src/lib/tools.ts`; `generate()` esegue fino a 6 "giri": se il modello chiede strumenti li esegue, aggiunge risultati al contesto e richiede la continuazione. Le chiamate sono salvate in `Msg.tools` e mostrate come etichette sopra la risposta; alla ripresa della chat vengono rimandate al modello (`toApi`).
- RAM libera: `app.ramFree` (comando `ram_free`, ogni 2,5 s) è mostrata in alto a destra. Durante il caricamento del modello la percentuale è mostrata da un anello che si riempie (`lib/Ring.svelte`) nella schermata della chat (con il numero al centro), nel selettore del modello e nella libreria.
- Esportazione: nella barra laterale ogni chat ha il pulsante "Esporta" (icona download, accanto a quello di eliminazione). `exportChat(id)` genera il Markdown (`chatMarkdown`: titolo, data, sezioni "Tu"/"Assistente"; ragionamento in `<details>`, strumenti, file e immagini riassunti in una riga) e il JSON completo della chat, poi chiama `chat_export`, che apre "Salva con nome" e salva nel formato scelto dall'estensione.
- Un'interruzione (`stop()`) usa un `AbortController`; il testo già ricevuto resta nel messaggio.
- Statistiche per messaggio (`Stats`): token di prompt e di risposta, tempo totale (`ms`) e token al secondo (`tps`).

## Markdown e codice (`md.ts`, `highlight.ts`)

- `render()` usa `marked` (GFM, `breaks: true`) con un renderer personalizzato per i blocchi di codice: intestazione con linguaggio e pulsante "Copia" (gestito per delega di eventi in `Chat.svelte`), corpo evidenziato con `highlight()`. Il risultato passa sempre da **DOMPurify**.
- `highlight(codice, linguaggio)` è un tokenizzatore a espressioni regolari: commenti, stringhe, numeri, opzioni (shell), parole chiave, chiamate di funzione, chiavi JSON. Riconosce JS/TS, Python, shell, JSON, C e derivati, Rust, Go, Java, PHP, SQL, CSS, HTML (con alias). Per `text`, `txt`, `log`, `diff`, `markdown`… non colora. Blocchi oltre 60.000 caratteri non vengono colorati.
- I colori sono le classi `.t-c .t-s .t-n .t-o .t-k .t-f` in `app.css`.
- Aggiungere un linguaggio: voce in `KEYWORDS`, eventuali alias in `ALIASES`, stile dei commenti in `LINE_COMMENT`/`BLOCK_COMMENT`.

## Viste

### Cerca (`Discover.svelte`)
Elenco dei modelli con colonne Modello / Parametri / File / Capacità e barra di compatibilità sul bordo sinistro. Il riquadro accanto al nome (`src/lib/Avatar.svelte`) mostra il logo di chi ha creato il modello originale (`maker`), chiesto con `hf_avatar` solo per le righe vicine allo schermo, quattro richieste alla volta, e tenuto in memoria finché l'app è aperta; senza logo resta l'iniziale su sfondo colorato. Lo stesso riquadro compare nella scelta del modello della chat vuota, con i testi allineati a sinistra: lì `maker` si ricava dal repository scaricato (`src/lib/maker.ts`, con `hf_details`); senza rete o senza repository resta l'iniziale. Un clic espande la riga ("accordion", uno alla volta) e carica con `hf_details` le versioni: ogni versione mostra quantizzazione, dimensione, stima di compatibilità colorata nel sottotitolo e un pulsante a icona per scaricare. Barra laterale con filtri applicati lato interfaccia (tranne uso e lingua, che rifanno la ricerca). **Tipo** (testo, immagini, audio, video) e **Quantizzazione** accettano più valori insieme: basta che il modello ne soddisfi uno. La classificazione per tipo è in `src/lib/modality.ts` e si basa sul compito dichiarato su Hugging Face (senza compito il modello conta come testo); per i compiti che llama.cpp non è fatto per eseguire la riga porta l'etichetta "Non compatibile", non si mostrano compatibilità né file consigliato e la riga espansa ha un avviso; scegliendo immagini, audio o video compare una nota sotto i pulsanti. Le quantizzazioni confrontano l'inizio del nome (`Q4` comprende `Q4_K_M`; `FP16` vale `F16`; `BF16` e `IQ…` sono voci a sé). "Solo modelli sbloccati" tiene quelli senza censure (`uncensored` di `hf_search`: nome del repository, autore compreso, o etichette contenenti `uncensored`, `abliterat`, `decensored`, `heretic`). Scorrimento infinito con un sentinella e un limite di pagine "sterili". Durante una nuova ricerca (non il caricamento di pagine successive) l'area dei risultati mostra un loader a tutta altezza, che diventa una barra con la percentuale appena Hugging Face inizia a rispondere (evento `search`; per le pagine successive la percentuale è accanto al loader in fondo); anche i placeholder "nessun risultato" ed errore occupano tutta l'altezza sotto la barra di ricerca.

### Impostazioni (`Settings.svelte`)
Tab-bar sotto l'intestazione, a tutta larghezza. Il primo elemento ("Impostazioni") mostra tutte le sezioni; le altre icone (con il nome sotto da 768 px di larghezza in su, solo icona sotto; la barra è alta 48 px in entrambi i casi) ne mostrano una: **Aspetto** (lingua: Automatica, Italiano o English; colore d'accento tra otto preimpostati, mostrati come schede in una griglia sempre piena: 8, 4 o 2 colonne a seconda della larghezza, con pallino colorato e nome (la scheda scelta ha il bordo nel colore d'accento), e interruttore "Mostra i loghi"; il colore è l'attributo `data-accent` su `<html>`, con i valori per tema chiaro e scuro in `app.css` e l'elenco in `src/lib/accents.ts`), **Assistente** (prompt di sistema), **Server API**, **Motore**, **Archiviazione** (cartella modelli, cronologia, file di configurazione), **Questo PC** (hardware), **Aggiornamenti**. Navigazione con le frecce sinistra/destra.

### Barra laterale (`App.svelte`)
Elenco delle chat per periodo, ricerca nelle chat e riquadro "Server API" con stato, indirizzo e pulsante per copiarlo. Con l'API disattivata mostra "Disattivato nelle impostazioni".

## Internazionalizzazione (`i18n.ts`)

Due dizionari (`it` e `en`) con le stesse chiavi; `Key` è derivato da `it`. La lingua è l'impostazione `language`: con `auto` (predefinito) segue il sistema operativo tramite `navigator.language` (italiano se inizia per `it`, altrimenti inglese). `main.ts` legge le impostazioni e chiama `setLang()` **prima** di importare `App.svelte`, perché alcuni moduli (`format.ts`: date e numeri; `voice.svelte.ts`: lingua della dettatura) leggono `lang` una volta sola all'avvio; per questo cambiare lingua da Impostazioni → Aspetto salva e ricarica la finestra (`changeLanguage`). `setLang()` imposta anche l'attributo `lang` di `<html>`. `t(chiave, variabili)` sostituisce i segnaposto `{n}`. `errText(e)` traduce i messaggi d'errore fissi dei comandi Rust (che restano in inglese, elencati in `ERRORS`) e lascia invariati quelli del sistema o della rete; va usato al posto di `String(e)` per gli errori mostrati all'utente. Nel browser di sviluppo il mock ricorda solo la lingua (in `localStorage`), così il cambio si può provare anche lì. **Ogni nuova stringa va aggiunta in entrambi i dizionari.**

## Tema

Variabili CSS in `app.css` (`:root` e `@media (prefers-color-scheme: dark)`): superfici (`--surface*`), testo (`--text*`), bordi, colore d'accento e colori di compatibilità (`--great`, `--good`, `--tight`, `--no`). Le classi `.c-great|good|tight|no` impostano `--c` per colorare badge e barre.

## Modalità demo (`mock.ts`)

Con `pnpm dev` nel browser (senza Tauri) `call()` risponde con dati di esempio. Utile per lavorare sull'interfaccia senza backend. Nuovi comandi vanno aggiunti anche qui. Lo stato del motore nel mock è fisso: arresti e avvii non lo cambiano.

## Sicurezza dell'interfaccia

- Niente `eval`; la CSP consente solo risorse proprie, `data:`/`blob:` per le immagini e connessioni al motore locale.
- Il menu contestuale del browser è disattivato, tranne nei campi di testo e nelle aree `.selectable`.
- I link nei messaggi non navigano l'app: il clic è intercettato in `Chat.svelte` e l'indirizzo viene copiato negli appunti.
