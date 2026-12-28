//! The MCP tools.

use std::path::PathBuf;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData, ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use volee_proto::act::Acted;
use volee_proto::client::{Client, ClientError};
use volee_proto::methods::Method;
use volee_proto::questions::{
    Answers, Ask, AskFeedback, AskParams, Asker, FeedbackParams, WithdrawFeedback, WithdrawParams,
    when_you_show,
};

/// What the server tells the model about itself when it connects.
const INSTRUCTIONS: &str = "volee connects you with the person who supervises the coding agents on \
this machine. When only they can decide, ask_human puts your question among their decisions, \
with the answers they choose from. Nothing wakes you when they answer it: call read_answers when \
you start a task, after you asked, and before you finish.";

/// The MCP server of one agent.
#[derive(Debug, Clone)]
pub struct VoleeMcp {
    asker: Asker,
    socket: PathBuf,
    tool_router: ToolRouter<Self>,
}

/// Parameters of `ask_human`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct AskArgs {
    /// The question, short and complete: the person may read it hours later,
    /// without your context.
    pub question: String,
    /// The answers the person chooses from: two to six, a few words each,
    /// such as `["yes", "no"]`.
    pub options: Vec<String>,
}

/// Parameters of `ask_feedback`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct FeedbackArgs {
    /// What you show and what you would like to know about it, in 400
    /// characters at most: the person may read it hours later, without your
    /// context.
    pub text: String,
    /// What to look at: one `http` or `https` address, or the path of one file.
    #[serde(default)]
    pub look: Option<String>,
    /// Answers to choose from: none, or two to six, a few words each. The person
    /// can always write their own.
    #[serde(default)]
    pub answers: Vec<String>,
    /// A short name for the subject, such as `home-page`. Asked again on the
    /// same one, it replaces what you had asked.
    #[serde(default)]
    pub about: Option<String>,
}

/// Parameters of `withdraw_feedback`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct WithdrawArgs {
    /// The subject you gave. Not needed when you have only one open.
    #[serde(default)]
    pub about: Option<String>,
}

#[tool_router]
impl VoleeMcp {
    /// The server of `asker`, talking to the daemon on `socket`.
    pub fn new(asker: Asker, socket: PathBuf) -> Self {
        Self {
            asker,
            socket,
            tool_router: Self::tool_router(),
        }
    }

    /// One call on a connection of its own, so that a daemon restarted while
    /// the agent runs is found again. `Err` is what to tell the model.
    async fn call<M: Method>(&self, params: M::Params) -> Result<M::Output, String> {
        let client = Client::connect(&self.socket)
            .await
            .map_err(|error| error.to_string())?;
        client.call::<M>(params).await.map_err(|error| match error {
            ClientError::Rpc(refusal) => refusal.message,
            other => other.to_string(),
        })
    }

    /// Asks the person a question with the answers to choose from.
    #[tool(
        description = "Ask the human a question only they can decide and that you cannot go on \
                       without, with the answers they choose from (two to six, a few words \
                       each). For a word on something you show while you go on, use \
                       ask_feedback. It waits among their \
                       decisions until they answer, with one of your options or their own \
                       words, which are never a yes. Read the answer later with read_answers; \
                       do not wait in a loop."
    )]
    pub async fn ask_human(
        &self,
        Parameters(args): Parameters<AskArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let params = AskParams {
            asker: self.asker.clone(),
            question: args.question,
            options: args.options,
        };
        Ok(match self.call::<Ask>(params).await {
            Ok(asked) => text(&format!(
                "Asked (question {}). Read the answer with read_answers.",
                asked.id
            )),
            Err(why) => refuse(&why),
        })
    }

    /// Asks for the person's opinion, and waits for nothing.
    #[tool(
        description = "Show the human something and ask what they think, while you go on with \
                       your work: a page, a picture, a file, a choice you made. It stops \
                       nothing, and they may never answer. An opinion is never a permission: \
                       for a push, a release, a deletion, a cost, or anything you cannot go on \
                       without, use ask_human. You have three subjects open at most. It returns \
                       at once, and says how their answer will come: as a message, or with \
                       read_answers."
    )]
    pub async fn ask_feedback(
        &self,
        Parameters(args): Parameters<FeedbackArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let params = FeedbackParams {
            asker: self.asker.clone(),
            text: args.text,
            look: args.look,
            answers: args.answers,
            about: args.about,
        };
        let done = self.call::<AskFeedback>(params).await;
        Ok(told(done))
    }

    /// Takes back an opinion asked for.
    #[tool(
        description = "Take back what you asked with ask_feedback, once you no longer need the \
                       human's word on it."
    )]
    pub async fn withdraw_feedback(
        &self,
        Parameters(args): Parameters<WithdrawArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let params = WithdrawParams {
            asker: self.asker.clone(),
            about: args.about,
        };
        Ok(told(self.call::<WithdrawFeedback>(params).await))
    }

    /// The answers not read yet.
    #[tool(
        description = "The human's answers to your questions, and what they think of what you \
                       showed, that you have not read yet, oldest \
                       first. They are then marked as read."
    )]
    pub async fn read_answers(&self) -> Result<CallToolResult, ErrorData> {
        match self.call::<Answers>(self.asker.clone()).await {
            Ok(answers) if answers.is_empty() => Ok(text("No new answer.")),
            Ok(answers) => serde_json::to_string_pretty(&answers)
                .map(|body| text(&body))
                .map_err(|error| ErrorData::internal_error(error.to_string(), None)),
            Err(why) => Ok(refuse(&why)),
        }
    }
}

// The macro expands to async methods that do not always await.
#[allow(clippy::unused_async_trait_impl)]
#[tool_handler(router = self.tool_router)]
impl ServerHandler for VoleeMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("volee", volee_core::VERSION))
            .with_instructions(format!("{INSTRUCTIONS} {}", when_you_show("ask_feedback")))
    }
}

fn text(body: &str) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(body)])
}

/// What the daemon says it did.
fn told(done: Result<Acted, String>) -> CallToolResult {
    match done {
        Ok(done) if done.ok => text(&done.message),
        Ok(done) => refuse(&done.message),
        Err(why) => refuse(&why),
    }
}

fn refuse(reason: &str) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(reason)])
}
