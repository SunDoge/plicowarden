use super::*;
fn input(width: u32) -> WorkspaceInput {
    WorkspaceInput {
        width,
        available: width,
        connected: false,
        utility: false,
        sidebar: true,
        overlay: false,
        detail: false,
        sections: Sections {
            vaults: true,
            items: true,
            folders: true,
            tools: true,
        },
        event: NavEvent::Render,
    }
}

#[test]
fn responsive_navigation_and_toolbar() {
    for width in [320, 359, 360, 639, 640, 899, 900, 1119, 1120, 1440] {
        for connected in [false, true] {
            let base = WorkspaceInput {
                connected,
                ..input(width)
            };
            let normal = project(base);
            assert_eq!(normal.actions.unwrap().len(), 2);
            assert_eq!(normal.actions.unwrap()[0].tool, Tool::Settings);
            assert_eq!(normal.actions.unwrap()[0].labelled, width >= 900);
            assert_eq!(
                normal.actions.unwrap()[1].tool,
                if connected {
                    Tool::NewItem
                } else {
                    Tool::Connect
                }
            );
            assert_eq!(
                normal.actions.unwrap()[1].labelled,
                if connected {
                    width >= 900
                } else {
                    width >= 360
                }
            );
            let click = project(WorkspaceInput {
                event: NavEvent::Header,
                ..base
            });
            assert_eq!(click.overlay, width < 900);
            assert_eq!(
                click.header,
                if width < 900 {
                    HeaderAction::Back
                } else {
                    HeaderAction::Expand
                }
            );
            let back = project(WorkspaceInput {
                event: NavEvent::Header,
                overlay: click.overlay,
                sidebar: click.sidebar,
                ..base
            });
            assert_eq!(back, normal);
            let details = project(WorkspaceInput {
                detail: true,
                ..base
            });
            assert_eq!(details.actions.is_none(), width < 640);
            assert_eq!(
                details.panes,
                if width < 640 {
                    PaneSet::Detail
                } else {
                    PaneSet::Split
                }
            );
            assert_eq!(
                project(WorkspaceInput {
                    utility: true,
                    ..base
                })
                .panes,
                PaneSet::Utility
            );
        }
    }
}
