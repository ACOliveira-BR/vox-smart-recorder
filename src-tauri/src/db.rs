use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Recording {
    pub id: String,
    pub title: String,
    pub original_path: String,
    pub sha256: String,
    pub source: String,
    pub format: String,
    pub duration_secs: f64,
    pub size_bytes: u64,
    pub status: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PromptTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub body: String,
    pub is_default: bool,
}

pub fn init_db(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS recordings (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            original_path TEXT NOT NULL,
            sha256 TEXT NOT NULL UNIQUE,
            source TEXT NOT NULL,
            format TEXT NOT NULL,
            duration_secs REAL NOT NULL DEFAULT 0,
            size_bytes INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'imported',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS transcriptions (
            id TEXT PRIMARY KEY,
            recording_id TEXT NOT NULL,
            engine TEXT NOT NULL,
            model TEXT NOT NULL,
            language TEXT NOT NULL,
            text_plain TEXT NOT NULL,
            json_path TEXT NOT NULL,
            md_path TEXT NOT NULL,
            created_at TEXT NOT NULL,
            FOREIGN KEY (recording_id) REFERENCES recordings(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS documents (
            id TEXT PRIMARY KEY,
            recording_id TEXT NOT NULL,
            prompt_id TEXT,
            title TEXT NOT NULL,
            content TEXT NOT NULL,
            output_path TEXT,
            created_at TEXT NOT NULL,
            FOREIGN KEY (recording_id) REFERENCES recordings(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS prompts (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            description TEXT NOT NULL,
            body TEXT NOT NULL,
            is_default INTEGER NOT NULL DEFAULT 0
        );

        CREATE VIRTUAL TABLE IF NOT EXISTS search_index USING fts5(
            recording_id UNINDEXED,
            title,
            transcription_text,
            document_text
        );
        ",
    )?;

    seed_default_prompts(&conn)?;
    Ok(conn)
}

fn seed_default_prompts(conn: &Connection) -> Result<()> {
    let defaults = [
        ("1", "Transcrição literal", "Mantém a fala exata com pontuação limpa.", "Revise apenas a pontuação básica sem alterar as palavras ditas:\n\n{{transcription}}", 1),
        ("2", "Transcrição revisada e organizada", "Corrige vícios de linguagem e divide em parágrafos.", "Organize a transcrição abaixo em parágrafos claros, removendo repetições e vícios de linguagem sem alterar o sentido:\n\n{{transcription}}", 0),
        ("3", "Resumo executivo", "Síntese objetiva dos pontos principais.", "Elabore um resumo executivo objetivo de {{filename}} ({{date}}), destacando contexto, pontos centrais e conclusões:\n\n{{transcription}}", 0),
        ("4", "Ata de reunião", "Ata administrativa formal e impessoal.", "Transforme a transcrição abaixo em uma ata administrativa formal.\nOrganize em: Identificação da reunião, Participantes ({{participants}}), Pauta, Assuntos discutidos, Deliberações, Encaminhamentos, Responsáveis e Prazos.\nUtilize linguagem institucional, objetiva e impessoal. Não invente informações; indique 'Não informado' quando ausente.\n\n{{transcription}}", 0),
        ("5", "Relatório técnico", "Estrutura técnica com diagnóstico e recomendações.", "Gere um relatório técnico a partir da gravação {{filename}} contendo: Objetivo, Análise Técnica, Pontos Críticos e Recomendações:\n\n{{transcription}}", 0),
        ("6", "Entrevista estruturada", "Organiza falas em formato de entrevista.", "Estruture o conteúdo abaixo como uma entrevista organizada por temas e perguntas-chave:\n\n{{transcription}}", 0),
        ("7", "Lista de decisões e encaminhamentos", "Extrai apenas o que foi decidido.", "Liste objetivamente todas as decisões tomadas e encaminhamentos definidos, diferenciando decisões de meras sugestões:\n\n{{transcription}}", 0),
        ("8", "Plano de ação com responsáveis e prazos", "Tabela de tarefas, donos e datas.", "Extraia um plano de ação em tabela Markdown com colunas: Ação | Responsável | Prazo | Observações. Use 'Não informado' se faltar dado:\n\n{{transcription}}", 0),
        ("9", "Extração de perguntas e respostas", "Mapeia dúvidas levantadas e respostas dadas.", "Extraia todas as perguntas feitas durante o áudio e suas respectivas respostas:\n\n{{transcription}}", 0),
        ("10", "Síntese por participante", "Agrupa contribuições por pessoa.", "Agrupe os principais argumentos e contribuições de cada participante identificado ({{participants}}):\n\n{{transcription}}", 0),
    ];

    for (id, name, desc, body, is_def) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO prompts (id, name, description, body, is_default) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, desc, body, is_def],
        )?;
    }
    Ok(())
}
