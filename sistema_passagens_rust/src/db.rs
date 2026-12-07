use crate::models::{Reserva, Voo};
use redb::{Database, ReadableTable, ReadableTableMetadata, TableDefinition};

const TABELA_VOOS: TableDefinition<u32, &str> = TableDefinition::new("voos");
const TABELA_RESERVAS: TableDefinition<&str, &str> = TableDefinition::new("reservas");

pub fn inicializar_banco() -> Result<Database, Box<dyn std::error::Error>> {
    let db = Database::create("passagens.redb")?;

    let write_txn = db.begin_write()?;
    let precisa_seed = {
        let table = write_txn.open_table(TABELA_VOOS)?;
        table.is_empty()?
    };

    if precisa_seed {
        let mut table = write_txn.open_table(TABELA_VOOS)?;
        let voos_iniciais = vec![
            Voo {
                id: 1,
                codigo: "AZ1020".into(),
                origem: "São Paulo (GRU)".into(),
                destino: "Salvador (SSA)".into(),
                lat_origem: -23.4356,
                lon_origem: -46.4731,
                lat_destino: -12.9086,
                lon_destino: -38.3225,
                data_partida: "2026-12-15 08:30".into(),
                preco: 650.00,
                assentos_disponiveis: 45,
                ativo: true,
            },
            Voo {
                id: 2,
                codigo: "GL2040".into(),
                origem: "Rio de Janeiro (GIG)".into(),
                destino: "Lisboa (LIS)".into(),
                lat_origem: -22.8099,
                lon_origem: -43.2505,
                lat_destino: 38.7742,
                lon_destino: -9.1342,
                data_partida: "2026-12-18 22:15".into(),
                preco: 3480.50,
                assentos_disponiveis: 2,
                ativo: true,
            },
            Voo {
                id: 3,
                codigo: "LA3090".into(),
                origem: "São Paulo (GRU)".into(),
                destino: "Nova York (JFK)".into(),
                lat_origem: -23.4356,
                lon_origem: -46.4731,
                lat_destino: 40.6413,
                lon_destino: -73.7781,
                data_partida: "2026-12-20 23:40".into(),
                preco: 4120.00,
                assentos_disponiveis: 8,
                ativo: true,
            },
            Voo {
                id: 4,
                codigo: "TP5012".into(),
                origem: "Salvador (SSA)".into(),
                destino: "Tóquio (HND)".into(),
                lat_origem: -12.9086,
                lon_origem: -38.3225,
                lat_destino: 35.5494,
                lon_destino: 139.7798,
                data_partida: "2026-12-28 11:00".into(),
                preco: 6890.00,
                assentos_disponiveis: 14,
                ativo: true,
            },
            Voo {
                id: 5,
                codigo: "AZ9999".into(),
                origem: "Brasília (BSB)".into(),
                destino: "Manaus (MAO)".into(),
                lat_origem: -15.8697,
                lon_origem: -47.9172,
                lat_destino: -3.0386,
                lon_destino: -60.0497,
                data_partida: "2025-01-10 10:00".into(),
                preco: 890.00,
                assentos_disponiveis: 10,
                ativo: false, // Voo legado inativo (cenário de manutenção)
            },
        ];

        for v in voos_iniciais {
            let json = serde_json::to_string(&v)?;
            table.insert(v.id, json.as_str())?;
        }
    }
    write_txn.commit()?;

    let write_res = db.begin_write()?;
    {
        let _ = write_res.open_table(TABELA_RESERVAS)?;
    }
    write_res.commit()?;

    Ok(db)
}

pub fn buscar_todos_voos(db: &Database) -> Result<Vec<Voo>, Box<dyn std::error::Error>> {
    let read_txn = db.begin_read()?;
    let table = read_txn.open_table(TABELA_VOOS)?;
    let mut lista: Vec<Voo> = Vec::new();
    for item in table.iter()? {
        let (_, val) = item?;
        let voo: Voo = serde_json::from_str(val.value())?;
        if voo.ativo {
            lista.push(voo);
        }
    }
    lista.sort_by_key(|v| v.id);
    Ok(lista)
}
pub fn obter_voo(db: &Database, id: u32) -> Result<Option<Voo>, Box<dyn std::error::Error>> {
    let read_txn = db.begin_read()?;
    let table = read_txn.open_table(TABELA_VOOS)?;
    if let Some(val) = table.get(id)? {
        Ok(Some(serde_json::from_str(val.value())?))
    } else {
        Ok(None)
    }
}

pub fn salvar_voo(db: &Database, voo: &Voo) -> Result<(), Box<dyn std::error::Error>> {
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(TABELA_VOOS)?;
        let json = serde_json::to_string(voo)?;
        table.insert(voo.id, json.as_str())?;
    }
    write_txn.commit()?;
    Ok(())
}

pub fn salvar_reserva(db: &Database, reserva: &Reserva) -> Result<(), Box<dyn std::error::Error>> {
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(TABELA_RESERVAS)?;
        let json = serde_json::to_string(reserva)?;
        table.insert(reserva.codigo_localizador.as_str(), json.as_str())?;
    }
    write_txn.commit()?;
    Ok(())
}

pub fn buscar_todas_reservas(db: &Database) -> Result<Vec<Reserva>, Box<dyn std::error::Error>> {
    let read_txn = db.begin_read()?;
    let table = read_txn.open_table(TABELA_RESERVAS)?;
    let mut lista = Vec::new();
    for item in table.iter()? {
        let (_, val) = item?;
        lista.push(serde_json::from_str(val.value())?);
    }
    Ok(lista)
}

pub fn remover_reserva(db: &Database, localizador: &str) -> Result<Option<Reserva>, Box<dyn std::error::Error>> {
    let write_txn = db.begin_write()?;
    let removida = {
        let mut table = write_txn.open_table(TABELA_RESERVAS)?;
        let res = match table.remove(localizador)? {
            Some(val) => Some(serde_json::from_str::<Reserva>(val.value())?),
            None => None,
        };
        res
    };
    write_txn.commit()?;
    Ok(removida)
}
