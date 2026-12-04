use serde::Deserialize;

#[derive(Deserialize)]
pub struct PromptContext {
    pub transcription: String,
    pub filename: String,
    pub date: String,
    pub duration: String,
    pub language: String,
    pub participants: String,
}

pub fn render_prompt(template: &str, ctx: &PromptContext) -> String {
    template
        .replace("{{transcription}}", &ctx.transcription)
        .replace("{{filename}}", &ctx.filename)
        .replace("{{date}}", &ctx.date)
        .replace("{{duration}}", &ctx.duration)
        .replace("{{language}}", &ctx.language)
        .replace("{{participants}}", &ctx.participants)
}
