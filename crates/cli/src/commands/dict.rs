use anyhow::Result;

use crate::cli::{DictCommand, LangArg};
use crate::context::Ctx;
use crate::output;

pub async fn run(ctx: &Ctx, cmd: DictCommand) -> Result<()> {
    let store = ctx.store()?;
    match cmd {
        DictCommand::Categories { lang } => {
            let list = store.categories(matches!(lang, LangArg::En)).await?;
            if ctx.json {
                return output::json(&list);
            }
            output::table(
                &["CF_ID", "NAME"],
                &list
                    .iter()
                    .map(|c| vec![c.cf_id.clone(), c.cf_name.clone()])
                    .collect::<Vec<_>>(),
            );
        }
        DictCommand::Terminals => {
            let list = store.terminals().await?;
            if ctx.json {
                return output::json(&list);
            }
            let rows = list
                .iter()
                .map(|t| {
                    vec![
                        t.name.clone(),
                        if t.screen_type == 1 {
                            "landscape".into()
                        } else {
                            "portrait".into()
                        },
                        if t.support_landscape_portrait == 1 {
                            "yes".into()
                        } else {
                            "no".into()
                        },
                        t.mm_id.clone(),
                    ]
                })
                .collect::<Vec<_>>();
            output::table(&["NAME", "SCREEN", "ROTATION", "MM_ID"], &rows);
        }
        DictCommand::Languages => {
            let list = store.languages().await?;
            if ctx.json {
                return output::json(&list);
            }
            let rows = list
                .iter()
                .map(|l| vec![l.code.clone(), l.en.clone(), l.lan_id.clone()])
                .collect::<Vec<_>>();
            output::table(&["CODE", "NAME", "LAN_ID"], &rows);
        }
    }
    Ok(())
}
