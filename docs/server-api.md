# Server API

Nook espone i modelli caricati con un'API HTTP **compatibile con OpenAI**, fornita da `llama-server`. Può essere usata da script, editor, altre app o da qualsiasi libreria che permetta di scegliere l'URL di base.

## Impostazioni

**Impostazioni → Server API**, in quest'ordine:

| Voce | Effetto |
| --- | --- |
| **Server API attivo** | Attiva o disattiva l'uso da parte di altri programmi (vedi sotto) |
| **Consenti l'accesso dalla rete locale** | Spento: solo questo PC (`127.0.0.1`). Acceso: ascolta su tutte le interfacce (`0.0.0.0`) |
| **Porta** | Default `8080`, intervallo 1024–65535 |
| **Chiave API** | Ogni richiesta deve avere `Authorization: Bearer <chiave>`. Non può restare vuota: Nook ne crea una casuale al primo avvio e se svuoti il campo ne genera un'altra. Puoi sostituirla con una tua |

Sotto, la pagina mostra l'indirizzo di base e gli esempi pronti (cURL, JavaScript, Python) già compilati con porta e chiave correnti, ciascuno con il pulsante per copiare.

Le modifiche si applicano **al prossimo caricamento del modello**; con un modello già in uso c'è il pulsante per riavviarlo.

## Indirizzo e endpoint

- URL di base: `http://localhost:<porta>/v1`
- Chat: `POST /v1/chat/completions` (anche in streaming con `"stream": true`)
- Modelli: `GET /v1/models` (offerto da `llama-server`) elenca il modello caricato.
- Embeddings: `POST /v1/embeddings` funziona **solo se il modello caricato è un modello di embedding** (per esempio BGE, nomic-embed, e5): Nook lo riconosce dall'intestazione GGUF e avvia `llama-server` con `--embeddings`. In quella modalità il server non genera testo, quindi la chat dell'app non risponde finché non carichi un modello di testo. Con un modello di testo `/v1/embeddings` risponde con un errore.
- Altri endpoint offerti da `llama-server` (per esempio `/health`) dipendono dalla versione di llama.cpp installata.
- Il server è attivo **solo mentre un modello è caricato**: senza modello non c'è nessun processo in ascolto.

## Esempio

```bash
curl http://localhost:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer LA_TUA_CHIAVE" \
  -d '{"messages":[{"role":"user","content":"Ciao"}]}'
```

```bash
curl http://localhost:8080/v1/embeddings \
  -H "Content-Type: application/json" \
  -d '{"input":"testo da trasformare in vettore"}'
```

Il modello da usare è quello caricato nell'app; il campo `model` può essere omesso. Per un modello con visione le immagini si passano come `image_url` (anche data URL) nei contenuti del messaggio.

## Attivo e disattivato

Il motore serve anche la chat dell'app, quindi non può essere spento senza scaricare il modello. L'opzione **Server API attivo** controlla soltanto l'esposizione:

| | API attiva (default) | API disattivata |
| --- | --- | --- |
| Indirizzo | `127.0.0.1` o `0.0.0.0` (se rete locale) | sempre `127.0.0.1` |
| Porta | quella scelta | una porta libera casuale, diversa a ogni avvio |
| Chiave | quella mostrata nelle impostazioni | una chiave casuale generata a ogni avvio |
| Chat dell'app | funziona | funziona |
| Altri programmi | possono collegarsi | non conoscono porta e chiave: non possono usare il server |
| Riquadro nella barra laterale | indirizzo e pulsante copia | "Disattivato nelle impostazioni" |

L'app conosce porta e chiave effettive grazie allo stato del motore (`Status.port`, `Status.key`) e la chat le usa sempre da lì, non dalle impostazioni.

## Sicurezza

- Lasciare "rete locale" spento a meno che serva davvero.
- La chiave è obbligatoria anche in locale, di proposito: `llama-server` risponde con `Access-Control-Allow-Origin` uguale all'origine della richiesta e non controlla l'intestazione `Host`, quindi senza chiave qualunque sito aperto nel browser (anche con DNS rebinding) potrebbe usare il modello e leggerne le risposte. Con la chiave, una pagina web non può farlo. `/health` resta pubblico (è così in `llama-server`); gli altri endpoint, `/props` compreso, richiedono la chiave (verificato sulla build b12405).
- Con la rete locale accesa la chiave protegge anche dagli altri dispositivi sulla stessa rete: non condividerla.
- Il traffico è HTTP in chiaro, adatto a una rete fidata. Per un uso su reti non fidate metti un proxy con TLS davanti.
- La chiave è salvata in chiaro in `settings.json` ([dati-e-configurazione.md](dati-e-configurazione.md)).
- Windows può chiedere di autorizzare il firewall alla prima apertura sulla rete locale.
