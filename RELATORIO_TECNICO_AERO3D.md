# Relatório Técnico de Análise e Diagnóstico — AERO-3D

- **Sistema:** Módulo de vendas de passagens AERO-3D (Rust + redb + Three.js)
- **Natureza:** Manutenção Corretiva (com componente Preventiva na validação de entrada)
- **Branch de trabalho:** `fix/regras-negocio-aero3d`
- **Commit baseline:** `a1ebdab` — Inicializa sistema de reservas aéreas AERO-3D
- **Último commit de código:** `51b6d5f` (o patch cobre `a1ebdab..51b6d5f`)
- **Data:** 2026-12-07
- **Patch entregue:** `correcao_regras_negocio_aero3d.patch`

---

## 1. Tabela de incidentes

Arquivo/linha referem-se ao baseline `a1ebdab`.

| ID | Sintoma observado | Arquivo / linha da causa raiz | Classificação | Solução implementada | Commit | Status |
|----|-------------------|-------------------------------|---------------|----------------------|--------|--------|
| INC-01 | Rotas desativadas (ex.: AZ9999, 2025-01-10) aparecem na lista e no globo 3D e podem ser compradas | `src/db.rs:107-117` (`buscar_todos_voos` devolve todos os registros da tabela de voos sem checar `ativo`), consumida em `src/main.rs:62-63` (`GET /api/voos`). A venda também não checava `voo.ativo` (`src/main.rs:~90-98`) | Corretiva | `buscar_todos_voos` passa a incluir só voos com `ativo == true`. `POST /api/reservas` passa a responder **409 "Voo inativo"** | Commit 1 `5e58d18` (filtro) e Commit 3 `4ce6f30` (bloqueio na venda) | Corrigido e evidenciado (200 e 409) |
| INC-02 | Localizador gerado para requisição com nome/documento vazios ou inválidos | `src/main.rs:85` (comentário BUG 2; nenhuma validação) e `src/main.rs:103-104` (payload gravado sem tratamento) | Corretiva + Preventiva (sanitização de entrada) | `trim()` em nome e documento; nome vazio ou com menos de 3 caracteres e documento vazio ou com menos de 5 caracteres retornam **400**. Os valores gravados já vão sem espaços nas pontas | Commit 2 `00f66a4` | Corrigido; evidência de 400 parcial (ver 2.2 e 5) |
| INC-03 | Overbooking: o voo GL2040 (2 assentos) aceita venda acima da capacidade, com saldo negativo no redb | `src/main.rs:94-95`: `if voo.assentos_disponiveis < 0`. Erro de fronteira (off-by-one): com 0 assentos a condição é falsa e a venda é liberada | Corretiva | Condição trocada para `<= 0`, retornando **409 "Voo lotado"** | Commit 3 `4ce6f30` | Corrigido e evidenciado (409) |

Observação sobre a reprodução: não foi anexada captura do comportamento **antes** da correção (baseline). A causa raiz acima vem da leitura do código do baseline, que já continha os comentários `BUG 1/2/3` nos pontos indicados.

---

## 2. Evidências de testes de regressão

Todas as capturas foram feitas com o servidor local em `http://localhost:8080`.

### 2.1 HTTP 200: só rotas ativas na lista de voos (INC-01)

```text
> curl.exe -i http://localhost:8080/api/voos
HTTP/1.1 200 OK
Server: tiny-http (Rust)
Date: Mon, 07 Dec 2026 00:51:24 GMT
Content-Type: application/json; charset=utf-8
Content-Length: 1034
```

O corpo traz 4 voos (ids 1 a 4: AZ1020, GL2040, LA3090, TP5012), todos com `"ativo":true`. O voo AZ9999 (id 5, `ativo:false` no seed) **não aparece**. Os campos do contrato JSON usados pelo Three.js (`lat_origem`, `lon_origem`, `lat_destino`, `lon_destino` etc.) continuam presentes.

### 2.2 HTTP 400: campos vazios (INC-02)

```text
> curl.exe --% -i -X POST http://localhost:8080/api/reservas -H "Content-Type: application/json" -d "{\"voo_id\":1,\"nome_passageiro\":\"   \",\"documento\":\"\"}"
HTTP/1.1 400 Bad Request
Server: tiny-http (Rust)
Date: Mon, 07 Dec 2026 01:06:30 GMT
Content-Type: application/json; charset=utf-8
Content-Length: 39

{"erro":"Nome do passageiro inválido"}
```

Nesta captura nome e documento estavam inválidos ao mesmo tempo, e a validação do nome é avaliada primeiro. Por isso a resposta **"Documento inválido"** (nome válido, documento vazio ou curto) não foi exercitada via HTTP.

### 2.3 HTTP 409: voo lotado e voo inativo (INC-03 e INC-01)

O voo GL2040 (id 2) tem 2 assentos. Duas vendas passam e a terceira, com 0 assentos, é bloqueada:

```text
> POST /api/reservas {"voo_id":2,"nome_passageiro":"Maria Silva","documento":"12345678900"}
HTTP/1.1 201 Created   (01:12:21)  {"codigo_localizador":"S24NDK",...,"voo_id":2}
HTTP/1.1 201 Created   (01:12:33)  {"codigo_localizador":"19KJTX",...,"voo_id":2}
HTTP/1.1 409 Conflict  (01:12:36)  {"erro":"Voo lotado"}
```

Venda em voo inativo (id 5, AZ9999):

```text
> POST /api/reservas {"voo_id":5,"nome_passageiro":"João Silva","documento":"12345678900"}
HTTP/1.1 409 Conflict  (01:13:04)  {"erro":"Voo inativo"}
```

### 2.4 Testes automatizados (`cargo test`)

```text
running 2 tests
test tests::valida_regras_capacidade_e_status_voo ... ok
test tests::valida_regras_passageiro ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

O `cargo build` emite 2 avisos `dead_code`: `passageiro_valido` (`src/main.rs:165`) e `pode_vender` (`src/main.rs:172`) não são chamadas pelo código de produção (ver seção 5).

---

## 3. Referência aos commits

Ordem cronológica (do mais antigo ao mais recente), autor `jon4thas`, 2026-12-06. A numeração "Commit 1 a 4" segue o roteiro da atividade.

| Ordem | Commit | Mensagem | Incidente(s) | Arquivos | Evidência associada |
|-------|--------|----------|--------------|----------|---------------------|
| baseline | `a1ebdab` | Inicializa sistema de reservas aéreas AERO-3D | — | — | — |
| Commit 1 | `5e58d18` | fix(api): filtrar voos inativos da malha disponível | INC-01 | `src/db.rs`, `src/main.rs` | HTTP 200 (2.1) |
| Commit 2 | `00f66a4` | fix(api): validar nome e documento do passageiro | INC-02 | `src/main.rs` | HTTP 400 (2.2) |
| Commit 3 | `4ce6f30` | fix(api): impedir venda em voo inativo ou lotado | INC-03 e INC-01 | `src/main.rs` | HTTP 409 (2.3) |
| Commit 4 | `51b6d5f` | test(api): cobrir validação de passageiro e capacidade | INC-02 e INC-03 | `src/main.rs` | `cargo test` (2.4) |
| extra | `d8b2573` | chore: ignorar artefatos locais do Rust | — (fora do patch) | `.gitignore` | — |

O commit `d8b2573` não faz parte dos 4 commits do roteiro. Ele ficou fora do patch, que cobre `a1ebdab..51b6d5f`.

--------|----------|--------------|----------|
| `a1ebdab` | Inicializa sistema de reservas aéreas AERO-3D | baseline | — |
| `5e58d18` | fix(api): filtrar voos inativos da malha disponível | INC-01 | `src/db.rs`, `src/main.rs` |
| `00f66a4` | fix(api): validar nome e documento do passageiro | INC-02 | `src/main.rs` |
| `4ce6f30` | fix(api): impedir venda em voo inativo ou lotado | INC-03 e INC-01 | `src/main.rs` |
| `51b6d5f` | test(api): cobrir validação de passageiro e capacidade | INC-02 e INC-03 | `src/main.rs` |
| `d8b2573` | chore: ignorar artefatos locais do Rust | — (fora do patch) | `.gitignore` |

---

## 4. Patch e `git apply --check`

- **Geração equivalente:** `git diff a1ebdab 51b6d5f -- sistema_passagens_rust`
- **Conteúdo:** apenas `sistema_passagens_rust/src/db.rs` e `sistema_passagens_rust/src/main.rs` (78 inserções, 24 remoções). Sem `target/`, sem `*.redb`, sem alterações no frontend (`static/`), preservando o contrato JSON.
- **Conferência:** o arquivo `correcao_regras_negocio_aero3d.patch` entregue é idêntico à saída de `git diff a1ebdab 51b6d5f -- sistema_passagens_rust`.
- **Teste de aplicação** (executado em um worktree limpo do commit `a1ebdab`):

```text
$ git apply --check correcao_regras_negocio_aero3d.patch
$ echo $?
0
```

Sem nenhuma saída e com código de saída 0: o patch aplica sem conflitos sobre o baseline.

Observações:
- O `.gitignore` (commit `d8b2573`) ficou de fora do patch, como esperado para "apenas código-fonte".
- No clone local do Windows todos os arquivos aparecem como modificados no `git status`. É só diferença de fim de linha (CRLF no disco, LF no índice): `git diff --ignore-space-at-eol` não mostra alterações.

---

## 5. Validação do documento e consistência do redb

**Validação do documento do passageiro**
- A regra implementada checa apenas se o documento não é vazio e se tem ao menos 5 bytes após o `trim()` (`len()` conta bytes, não caracteres).
- Não há validação de formato nem de dígitos verificadores (CPF/RG/passaporte). Um valor como `12345678900` é aceito.
- O caminho de resposta "Documento inválido" não foi exercitado via HTTP (ver 2.2). Só foi coberto no teste unitário `valida_regras_passageiro`.

**Consistência do redb: não testada**
- Não foi inspecionado o `passagens.redb` após as vendas, e não foi feito um `GET /api/voos` depois delas para confirmar `assentos_disponiveis = 0` no GL2040. O 409 na 3ª tentativa indica que o saldo não ficou negativo, mas isso é indireto.
- `salvar_voo` e `salvar_reserva` usam transações de escrita **separadas** (`src/db.rs`). O patch passou a retornar 500 se qualquer uma falhar, mas não há rollback: se a segunda falhar, o assento já foi decrementado sem reserva correspondente. Isso não foi reproduzido nem corrigido.
- O servidor processa as requisições em um laço sequencial (`for ... in server.incoming_requests()`), o que reduz o risco de venda simultânea do último assento. Não foi feito teste de concorrência.

---

## 6. Limitações e pontos de atenção

1. **Testes unitários não cobrem o handler.** `passageiro_valido` e `pode_vender` são funções auxiliares duplicadas, não chamadas pelo código de produção (avisos `dead_code`). Os testes passam mesmo que o handler seja alterado. Recomenda-se usar essas funções no handler.
2. **Formatação do patch.** O bloco da venda em `main.rs` ficou com indentação inconsistente, o patch remove uma linha em branco antes de `obter_voo` e o arquivo termina sem quebra de linha. É cosmético e não afeta o `git apply --check`.
3. **Sem captura "antes".** Não há evidência do defeito reproduzido no baseline (venda com 0 assentos, voo inativo na lista, localizador com campos vazios).
4. **Sem captura do globo 3D.** A evidência do INC-01 é a resposta da API (200). Não há print do navegador mostrando o globo sem a rota AZ9999.
