mod db;
mod models;

use models::{NovaReservaPayload, Reserva};
use rand::Rng;
use std::fs;
use tiny_http::{Header, Method, Response, Server, StatusCode};

fn gerar_localizador() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

fn json_header() -> Header {
    Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]).unwrap()
}

fn responder_json(req: tiny_http::Request, status: u16, body: String) {
    let response = Response::from_string(body)
        .with_status_code(StatusCode(status))
        .with_header(json_header());
    let _ = req.respond(response);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = db::inicializar_banco()?;
    let server = Server::http("0.0.0.0:8080").expect("Falha ao iniciar servidor na porta 8080");

    println!("=========================================================");
    println!("  AERO-3D RUST ENGINE | Servidor Web & API REST Ativos   ");
    println!("  Acesse no navegador: http://localhost:8080             ");
    println!("  Banco local vinculado: passagens.redb                  ");
    println!("=========================================================");

    for mut request in server.incoming_requests() {
        let url = request.url().to_string();
        let method = request.method().clone();

        match (method, url.as_str()) {
            // Servir arquivos estáticos da interface Web 3D
            (Method::Get, "/") | (Method::Get, "/index.html") => {
                let html = fs::read_to_string("static/index.html").unwrap_or_else(|_| "<h1>Erro: static/index.html nao encontrado</h1>".into());
                let header = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap();
                let _ = request.respond(Response::from_string(html).with_header(header));
            }
            (Method::Get, "/style.css") => {
                let css = fs::read_to_string("static/style.css").unwrap_or_default();
                let header = Header::from_bytes(&b"Content-Type"[..], &b"text/css; charset=utf-8"[..]).unwrap();
                let _ = request.respond(Response::from_string(css).with_header(header));
            }
            (Method::Get, "/app.js") => {
                let js = fs::read_to_string("static/app.js").unwrap_or_default();
                let header = Header::from_bytes(&b"Content-Type"[..], &b"application/javascript; charset=utf-8"[..]).unwrap();
                let _ = request.respond(Response::from_string(js).with_header(header));
            }

            // API REST: Listar voos
            (Method::Get, "/api/voos") => {
                match db::buscar_todos_voos(&db) {
                    Ok(voos) => responder_json(request, 200, serde_json::to_string(&voos).unwrap()),
                    Err(e) => responder_json(request, 500, format!(r#"{{"erro":"{}"}}"#, e)),
                }
            }

            // API REST: Comprar passagem
            (Method::Post, "/api/reservas") => {
                let mut content = String::new();
                if request.as_reader().read_to_string(&mut content).is_err() {
                    responder_json(request, 400, r#"{"erro":"Corpo inválido"}"#.into());
                    continue;
                }

                let payload: NovaReservaPayload = match serde_json::from_str(&content) {
                    Ok(p) => p,
                    Err(_) => {
                        responder_json(request, 400, r#"{"erro":"JSON malformado"}"#.into());
                        continue;
                    }
                };

                let nome = payload.nome_passageiro.trim();
                let documento = payload.documento.trim();

                if nome.is_empty() || nome.len() < 3 {
                    responder_json(request, 400, r#"{"erro":"Nome do passageiro inválido"}"#.into());
                    continue;
                }
                if documento.is_empty() || documento.len() < 5 {
                    responder_json(request, 400, r#"{"erro":"Documento inválido"}"#.into());
                    continue;
                }

                let mut voo = match db::obter_voo(&db, payload.voo_id) {
                    Ok(Some(v)) => v,
                    _ => {
                        responder_json(request, 404, r#"{"erro":"Voo não encontrado"}"#.into());
                        continue;
                    }
                };

                if !voo.ativo {
                 responder_json(request, 409, r#"{"erro":"Voo inativo"}"#.into());
                 continue;
             }
             if voo.assentos_disponiveis <= 0 {
                 responder_json(request, 409, r#"{"erro":"Voo lotado"}"#.into());
                 continue;
             }

             let localizador = gerar_localizador();
             let reserva = Reserva {
                 codigo_localizador: localizador.clone(),
                 nome_passageiro: nome.to_string(),
                 documento: documento.to_string(),
                 voo_id: voo.id,
             };

             voo.assentos_disponiveis -= 1;
             if let Err(e) = db::salvar_voo(&db, &voo) {
                 responder_json(request, 500, format!(r#"{{"erro":"Falha ao atualizar assentos: {}"}}"#, e));
                 continue;
             }
             if let Err(e) = db::salvar_reserva(&db, &reserva) {
                 responder_json(request, 500, format!(r#"{{"erro":"Falha ao salvar reserva: {}"}}"#, e));
                 continue;
             }

             responder_json(request, 201, serde_json::to_string(&reserva).unwrap());
            }

            // API REST: Listar reservas
            (Method::Get, "/api/reservas") => {
                match db::buscar_todas_reservas(&db) {
                    Ok(res) => responder_json(request, 200, serde_json::to_string(&res).unwrap()),
                    Err(e) => responder_json(request, 500, format!(r#"{{"erro":"{}"}}"#, e)),
                }
            }

            // API REST: Cancelar reserva (/api/reservas/XXXXXX)
            (Method::Delete, path) if path.starts_with("/api/reservas/") => {
                let loc = path.trim_start_matches("/api/reservas/").to_uppercase();
                match db::remover_reserva(&db, &loc) {
                    Ok(Some(reserva)) => {
                        if let Ok(Some(mut voo)) = db::obter_voo(&db, reserva.voo_id) {
                            voo.assentos_disponiveis += 1;
                            let _ = db::salvar_voo(&db, &voo);
                        }
                        responder_json(request, 200, r#"{"mensagem":"Reserva cancelada"}"#.into());
                    }
                    Ok(None) => responder_json(request, 404, r#"{"erro":"Localizador não encontrado"}"#.into()),
                    Err(e) => responder_json(request, 500, format!(r#"{{"erro":"{}"}}"#, e)),
                }
            }

            _ => responder_json(request, 404, r#"{"erro":"Rota não encontrada"}"#.into()),
        }
    }

    Ok(())
}

fn passageiro_valido(nome: &str, documento: &str) -> bool {
    let nome = nome.trim();
    let documento = documento.trim();
    !nome.is_empty() && nome.len() >= 3
        && !documento.is_empty() && documento.len() >= 5
}

fn pode_vender(voo_ativo: bool, assentos: i32) -> bool {
    voo_ativo && assentos > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valida_regras_passageiro() {
        assert!(!passageiro_valido("", "12345"));      // nome vazio -> inválido
        assert!(!passageiro_valido("   ", "12345"));   // nome só espaços -> inválido
        assert!(!passageiro_valido("Maria", ""));      // documento vazio -> inválido
        assert!(!passageiro_valido("Maria", "   "));   // documento só espaços -> inválido
        assert!(passageiro_valido("Maria", "12345"));  // válido
    }

    #[test]
    fn valida_regras_capacidade_e_status_voo() {
        assert!(!pode_vender(true, 0));   // assentos zero -> lotado
        assert!(!pode_vender(true, -1));  // assentos negativos -> lotado
        assert!(pode_vender(true, 1));    // assentos positivos -> permitido
        assert!(!pode_vender(false, 10)); // voo inativo -> bloqueado
    }
}