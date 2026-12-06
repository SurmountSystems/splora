use crate::style_rule::{GpuiOutcome, StyleRule};

pub fn rules() -> &'static [StyleRule] {
    RULES
}

static RULES: &[StyleRule] = &[
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "#blockchain-container",
        properties: &[
            ("position", "relative"),
            ("overflow-x", "scroll"),
            ("overflow-y", "hidden"),
            ("scrollbar-width", "none"),
            ("-ms-overflow-style", "none"),
            ("width", "100%"),
            ("transform", "translateX(0px)"),
            ("transition", "transform 0"),
        ],
        leptos_css: "position: relative; overflow-x: scroll; overflow-y: hidden; scrollbar-width: none; -ms-overflow-style: none; width: 100%; transform: translateX(0px); transition: transform 0;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "#blockchain-container.with-menu",
        properties: &[("width", "calc(100% + 120px)")],
        leptos_css: "width: calc(100% + 120px);",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "#blockchain-container::-webkit-scrollbar",
        properties: &[("display", "none")],
        leptos_css: "display: none;",
        gpui: GpuiOutcome::NotAWidget { feature: "pseudo" },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".blockchain-wrapper",
        properties: &[("position", "relative")],
        leptos_css: "position: relative;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".blockchain-wrapper .reset-scroll",
        properties: &[
            ("position", "absolute"),
            ("top", "50%"),
            ("transform", "translateY(-50%)"),
            ("font-size", "50px"),
            ("z-index", "10"),
            ("cursor", "pointer"),
            ("opacity", "0.8"),
            ("transition", "opacity 500ms"),
            (
                "background",
                "radial-gradient(var(--bg) 0%, transparent 50%)",
            ),
        ],
        leptos_css: "position: absolute; top: 50%; transform: translateY(-50%); font-size: 50px; z-index: 10; cursor: pointer; opacity: 0.8; transition: opacity 500ms; background: radial-gradient(var(--bg) 0%, transparent 50%);",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".blockchain-wrapper .reset-scroll:hover",
        properties: &[("opacity", "1"), ("transition", "opacity 300ms")],
        leptos_css: "opacity: 1; transition: opacity 300ms;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".blockchain-wrapper .reset-scroll.hidden",
        properties: &[
            ("opacity", "0"),
            ("cursor", "inherit"),
            ("pointer-events", "none"),
            ("transition", "opacity 500ms"),
        ],
        leptos_css: "opacity: 0; cursor: inherit; pointer-events: none; transition: opacity 500ms;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".blockchain-wrapper.time-ltr .reset-scroll",
        properties: &[
            ("right", "10px"),
            ("transform", "translateY(-50%) rotateZ(180deg)"),
        ],
        leptos_css: "right: 10px; transform: translateY(-50%) rotateZ(180deg);",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".blockchain-wrapper.time-rtl .reset-scroll",
        properties: &[("left", "10px")],
        leptos_css: "left: 10px;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".blockchain-wrapper:hover",
        properties: &[("cursor", "grab")],
        leptos_css: "cursor: grab;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".blockchain-wrapper:active",
        properties: &[("cursor", "grabbing")],
        leptos_css: "cursor: grabbing;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".warning-label",
        properties: &[
            ("position", "relative"),
            ("text-align", "center"),
            ("font-weight", "bold"),
            ("font-size", "12px"),
            ("padding", "6px 4px"),
            ("margin-top", "-10px"),
        ],
        leptos_css: "position: relative; text-align: center; font-weight: bold; font-size: 12px; padding: 6px 4px; margin-top: -10px;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "body",
        properties: &[
            ("margin", "0"),
            ("padding", "0"),
            ("background", "#000"),
            ("overflow", "hidden"),
        ],
        leptos_css: "margin: 0; padding: 0; background: #000; overflow: hidden;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".pyro > .inner",
        properties: &[
            ("z-index", "100"),
            ("position", "absolute"),
            ("width", "5px"),
            ("height", "5px"),
            ("border-radius", "50%"),
            (
                "-moz-animation",
                "1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position",
            ),
            (
                "-webkit-animation",
                "1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position",
            ),
            (
                "-o-animation",
                "1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position",
            ),
            (
                "-ms-animation",
                "1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position",
            ),
            (
                "animation",
                "1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position",
            ),
        ],
        leptos_css: "z-index: 100; position: absolute; width: 5px; height: 5px; border-radius: 50%; -moz-animation: 1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position; -webkit-animation: 1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position; -o-animation: 1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position; -ms-animation: 1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position; animation: 1.25s ease-out infinite bang, 1.25s ease-in infinite gravity, 10s linear infinite position;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".pyro > .inner.b",
        properties: &[
            ("-moz-animation-delay", "-4.35s, -4.35s, -4.35s"),
            ("-webkit-animation-delay", "-4.35s, -4.35s, -4.35s"),
            ("-o-animation-delay", "-4.35s, -4.35s, -4.35s"),
            ("-ms-animation-delay", "-4.35s, -4.35s, -4.35s"),
            ("animation-delay", "-4.35s, -4.35s, -4.35s"),
            ("-moz-animation-duration", "1.45s, 1.45s, 11.6s"),
            ("-webkit-animation-duration", "1.45s, 1.45s, 11.6s"),
            ("-o-animation-duration", "1.45s, 1.45s, 11.6s"),
            ("-ms-animation-duration", "1.45s, 1.45s, 11.6s"),
            ("animation-duration", "1.45s, 1.45s, 11.6s"),
        ],
        leptos_css: "-moz-animation-delay: -4.35s, -4.35s, -4.35s; -webkit-animation-delay: -4.35s, -4.35s, -4.35s; -o-animation-delay: -4.35s, -4.35s, -4.35s; -ms-animation-delay: -4.35s, -4.35s, -4.35s; animation-delay: -4.35s, -4.35s, -4.35s; -moz-animation-duration: 1.45s, 1.45s, 11.6s; -webkit-animation-duration: 1.45s, 1.45s, 11.6s; -o-animation-duration: 1.45s, 1.45s, 11.6s; -ms-animation-duration: 1.45s, 1.45s, 11.6s; animation-duration: 1.45s, 1.45s, 11.6s;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: ".pyro > .inner.c",
        properties: &[
            ("-moz-animation-delay", "-3.2s, -3.2s, -3.2s"),
            ("-webkit-animation-delay", "-3.2s, -3.2s, -3.2s"),
            ("-o-animation-delay", "-3.2s, -3.2s, -3.2s"),
            ("-ms-animation-delay", "-3.2s, -3.2s, -3.2s"),
            ("animation-delay", "-3.2s, -3.2s, -3.2s"),
            ("-moz-animation-duration", "1.6s, 1.6s, 12.8s"),
            ("-webkit-animation-duration", "1.6s, 1.6s, 12.8s"),
            ("-o-animation-duration", "1.6s, 1.6s, 12.8s"),
            ("-ms-animation-duration", "1.6s, 1.6s, 12.8s"),
            ("animation-duration", "1.6s, 1.6s, 12.8s"),
        ],
        leptos_css: "-moz-animation-delay: -3.2s, -3.2s, -3.2s; -webkit-animation-delay: -3.2s, -3.2s, -3.2s; -o-animation-delay: -3.2s, -3.2s, -3.2s; -ms-animation-delay: -3.2s, -3.2s, -3.2s; animation-delay: -3.2s, -3.2s, -3.2s; -moz-animation-duration: 1.6s, 1.6s, 12.8s; -webkit-animation-duration: 1.6s, 1.6s, 12.8s; -o-animation-duration: 1.6s, 1.6s, 12.8s; -ms-animation-duration: 1.6s, 1.6s, 12.8s; animation-duration: 1.6s, 1.6s, 12.8s;",
        gpui: GpuiOutcome::Paint,
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes bang 0%, 15%",
        properties: &[("box-sizing", "none")],
        leptos_css: "box-sizing: none;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes bang 84%",
        properties: &[(
            "box-shadow",
            "-30.55vw -35.21vw red, -5.02vw 3.14vw #ff3700, -34.43vw -25.7vw #7b00ff, -31.04vw -7.15vw #00f7ff, -13.17vw -15.02vw #00ff48, 5.57vw -39.09vw #0d00ff, -12.3vw -11.81vw #00ff7b, -32.59vw -0.55vw #00fff2, -28.32vw -0.6666666667px #4f0, -12.3vw -18.22vw #7f0, -40.16vw -21.81vw #00ffbf, -27.54vw -38.03vw #00ff3c, -33.07vw -33.56vw #02f, -16.38vw -17.44vw #eaff00, 0.71vw -14.92vw #26ff00, -17.06vw -22.78vw #8400ff, -31.52vw -24.72vw #0048ff, -32.59vw -0.94vw #00ff59, -29.58vw -0.84vw #001eff, -32.2vw -4.34vw #3f0, 0.3333333333px -4.82vw #0fc, -35.99vw -5.89vw #0015ff, 2.85vw -1.33vw #8cff00, -16.38vw -27.35vw #f80, -4.72vw -5.99vw #f0b, 3.24vw -11.04vw #ff00e1, -18.8vw -19.09vw #ff7b00, -1.42vw -2.39vw #ff0037, -14.53vw -26.57vw #0fa, -1.91vw -6.18vw #ff0004, 1.29vw -22.1vw #7f0, -25.79vw -4.24vw #ff4800, -11.81vw -9.29vw #bfff00, -23.46vw -8.8vw #6200ff, -29.87vw -22.49vw #ff0062, 7.61vw -12.49vw #ffbf00, 2.65vw 4.3vw #95ff00, -7.93vw 0.61vw #ffc800, -33.37vw -24.05vw #2f0, -21.91vw -24.34vw #08f, -0.94vw -23.66vw #ff1a00, 8.09vw -39.77vw #04f, -36.96vw -32.2vw #84ff00, -10.06vw -5.02vw #f02, -16.96vw -16.47vw #ffc800, 1.97vw -18.61vw #ff0059, -3.95vw -5.4vw #0400ff, -19.39vw -6.47vw #ffd500, -34.82vw -0.55vw #0051ff, -8.22vw -28.12vw #f7ff00, -18.8vw -17.93vw #80f",
        )],
        leptos_css: "box-shadow: -30.55vw -35.21vw red, -5.02vw 3.14vw #ff3700, -34.43vw -25.7vw #7b00ff, -31.04vw -7.15vw #00f7ff, -13.17vw -15.02vw #00ff48, 5.57vw -39.09vw #0d00ff, -12.3vw -11.81vw #00ff7b, -32.59vw -0.55vw #00fff2, -28.32vw -0.6666666667px #4f0, -12.3vw -18.22vw #7f0, -40.16vw -21.81vw #00ffbf, -27.54vw -38.03vw #00ff3c, -33.07vw -33.56vw #02f, -16.38vw -17.44vw #eaff00, 0.71vw -14.92vw #26ff00, -17.06vw -22.78vw #8400ff, -31.52vw -24.72vw #0048ff, -32.59vw -0.94vw #00ff59, -29.58vw -0.84vw #001eff, -32.2vw -4.34vw #3f0, 0.3333333333px -4.82vw #0fc, -35.99vw -5.89vw #0015ff, 2.85vw -1.33vw #8cff00, -16.38vw -27.35vw #f80, -4.72vw -5.99vw #f0b, 3.24vw -11.04vw #ff00e1, -18.8vw -19.09vw #ff7b00, -1.42vw -2.39vw #ff0037, -14.53vw -26.57vw #0fa, -1.91vw -6.18vw #ff0004, 1.29vw -22.1vw #7f0, -25.79vw -4.24vw #ff4800, -11.81vw -9.29vw #bfff00, -23.46vw -8.8vw #6200ff, -29.87vw -22.49vw #ff0062, 7.61vw -12.49vw #ffbf00, 2.65vw 4.3vw #95ff00, -7.93vw 0.61vw #ffc800, -33.37vw -24.05vw #2f0, -21.91vw -24.34vw #08f, -0.94vw -23.66vw #ff1a00, 8.09vw -39.77vw #04f, -36.96vw -32.2vw #84ff00, -10.06vw -5.02vw #f02, -16.96vw -16.47vw #ffc800, 1.97vw -18.61vw #ff0059, -3.95vw -5.4vw #0400ff, -19.39vw -6.47vw #ffd500, -34.82vw -0.55vw #0051ff, -8.22vw -28.12vw #f7ff00, -18.8vw -17.93vw #80f;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes bang 85%, 100%",
        properties: &[("box-sizing", "none")],
        leptos_css: "box-sizing: none;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes gravity 0%",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes gravity 15%",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "1"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 1;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes gravity 84%",
        properties: &[
            ("transform", "translateY(400px)"),
            ("-moz-transform", "translateY(400px)"),
            ("-webkit-transform", "translateY(400px)"),
            ("-o-transform", "translateY(400px)"),
            ("-ms-transform", "translateY(400px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(400px); -moz-transform: translateY(400px); -webkit-transform: translateY(400px); -o-transform: translateY(400px); -ms-transform: translateY(400px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes gravity 85%, 100%",
        properties: &[
            ("transform", "translateY(200px)"),
            ("-moz-transform", "translateY(200px)"),
            ("-webkit-transform", "translateY(200px)"),
            ("-o-transform", "translateY(200px)"),
            ("-ms-transform", "translateY(200px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(200px); -moz-transform: translateY(200px); -webkit-transform: translateY(200px); -o-transform: translateY(200px); -ms-transform: translateY(200px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes position 0%, 12.4%",
        properties: &[("margin-top", "10vw"), ("margin-left", "50%")],
        leptos_css: "margin-top: 10vw; margin-left: 50%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes position 12.5%, 24.9%",
        properties: &[("margin-top", "22vw"), ("margin-left", "35%")],
        leptos_css: "margin-top: 22vw; margin-left: 35%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes position 25%, 37.4%",
        properties: &[("margin-top", "15vw"), ("margin-left", "80%")],
        leptos_css: "margin-top: 15vw; margin-left: 80%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes position 37.5%, 49.9%",
        properties: &[("margin-top", "28vw"), ("margin-left", "72%")],
        leptos_css: "margin-top: 28vw; margin-left: 72%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes position 50%, 62.4%",
        properties: &[("margin-top", "22vw"), ("margin-left", "37%")],
        leptos_css: "margin-top: 22vw; margin-left: 37%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes position 62.5%, 74.9%",
        properties: &[("margin-top", "10vw"), ("margin-left", "66%")],
        leptos_css: "margin-top: 10vw; margin-left: 66%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes position 75%, 87.4%",
        properties: &[("margin-top", "25vw"), ("margin-left", "49%")],
        leptos_css: "margin-top: 25vw; margin-left: 49%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@keyframes position 87.5%, 99.9%",
        properties: &[("margin-top", "18vw"), ("margin-left", "58%")],
        leptos_css: "margin-top: 18vw; margin-left: 58%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes gravity { 0% }",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes gravity { 15% }",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "1"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 1;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes gravity { 84% }",
        properties: &[
            ("transform", "translateY(400px)"),
            ("-moz-transform", "translateY(400px)"),
            ("-webkit-transform", "translateY(400px)"),
            ("-o-transform", "translateY(400px)"),
            ("-ms-transform", "translateY(400px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(400px); -moz-transform: translateY(400px); -webkit-transform: translateY(400px); -o-transform: translateY(400px); -ms-transform: translateY(400px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes gravity { 85%, 100% }",
        properties: &[
            ("transform", "translateY(200px)"),
            ("-moz-transform", "translateY(200px)"),
            ("-webkit-transform", "translateY(200px)"),
            ("-o-transform", "translateY(200px)"),
            ("-ms-transform", "translateY(200px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(200px); -moz-transform: translateY(200px); -webkit-transform: translateY(200px); -o-transform: translateY(200px); -ms-transform: translateY(200px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes gravity { 0% }",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes gravity { 15% }",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "1"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 1;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes gravity { 84% }",
        properties: &[
            ("transform", "translateY(400px)"),
            ("-moz-transform", "translateY(400px)"),
            ("-webkit-transform", "translateY(400px)"),
            ("-o-transform", "translateY(400px)"),
            ("-ms-transform", "translateY(400px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(400px); -moz-transform: translateY(400px); -webkit-transform: translateY(400px); -o-transform: translateY(400px); -ms-transform: translateY(400px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes gravity { 85%, 100% }",
        properties: &[
            ("transform", "translateY(200px)"),
            ("-moz-transform", "translateY(200px)"),
            ("-webkit-transform", "translateY(200px)"),
            ("-o-transform", "translateY(200px)"),
            ("-ms-transform", "translateY(200px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(200px); -moz-transform: translateY(200px); -webkit-transform: translateY(200px); -o-transform: translateY(200px); -ms-transform: translateY(200px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes gravity { 0% }",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes gravity { 15% }",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "1"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 1;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes gravity { 84% }",
        properties: &[
            ("transform", "translateY(400px)"),
            ("-moz-transform", "translateY(400px)"),
            ("-webkit-transform", "translateY(400px)"),
            ("-o-transform", "translateY(400px)"),
            ("-ms-transform", "translateY(400px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(400px); -moz-transform: translateY(400px); -webkit-transform: translateY(400px); -o-transform: translateY(400px); -ms-transform: translateY(400px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes gravity { 85%, 100% }",
        properties: &[
            ("transform", "translateY(200px)"),
            ("-moz-transform", "translateY(200px)"),
            ("-webkit-transform", "translateY(200px)"),
            ("-o-transform", "translateY(200px)"),
            ("-ms-transform", "translateY(200px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(200px); -moz-transform: translateY(200px); -webkit-transform: translateY(200px); -o-transform: translateY(200px); -ms-transform: translateY(200px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes gravity { 0% }",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes gravity { 15% }",
        properties: &[
            ("transform", "translateY(0px)"),
            ("-moz-transform", "translateY(0px)"),
            ("-webkit-transform", "translateY(0px)"),
            ("-o-transform", "translateY(0px)"),
            ("-ms-transform", "translateY(0px)"),
            ("opacity", "1"),
        ],
        leptos_css: "transform: translateY(0px); -moz-transform: translateY(0px); -webkit-transform: translateY(0px); -o-transform: translateY(0px); -ms-transform: translateY(0px); opacity: 1;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes gravity { 84% }",
        properties: &[
            ("transform", "translateY(400px)"),
            ("-moz-transform", "translateY(400px)"),
            ("-webkit-transform", "translateY(400px)"),
            ("-o-transform", "translateY(400px)"),
            ("-ms-transform", "translateY(400px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(400px); -moz-transform: translateY(400px); -webkit-transform: translateY(400px); -o-transform: translateY(400px); -ms-transform: translateY(400px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes gravity { 85%, 100% }",
        properties: &[
            ("transform", "translateY(200px)"),
            ("-moz-transform", "translateY(200px)"),
            ("-webkit-transform", "translateY(200px)"),
            ("-o-transform", "translateY(200px)"),
            ("-ms-transform", "translateY(200px)"),
            ("opacity", "0"),
        ],
        leptos_css: "transform: translateY(200px); -moz-transform: translateY(200px); -webkit-transform: translateY(200px); -o-transform: translateY(200px); -ms-transform: translateY(200px); opacity: 0;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes position { 0%, 12.4% }",
        properties: &[("margin-top", "10vw"), ("margin-left", "50%")],
        leptos_css: "margin-top: 10vw; margin-left: 50%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes position { 12.5%, 24.9% }",
        properties: &[("margin-top", "22vw"), ("margin-left", "35%")],
        leptos_css: "margin-top: 22vw; margin-left: 35%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes position { 25%, 37.4% }",
        properties: &[("margin-top", "15vw"), ("margin-left", "80%")],
        leptos_css: "margin-top: 15vw; margin-left: 80%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes position { 37.5%, 49.9% }",
        properties: &[("margin-top", "28vw"), ("margin-left", "72%")],
        leptos_css: "margin-top: 28vw; margin-left: 72%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes position { 50%, 62.4% }",
        properties: &[("margin-top", "22vw"), ("margin-left", "37%")],
        leptos_css: "margin-top: 22vw; margin-left: 37%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes position { 62.5%, 74.9% }",
        properties: &[("margin-top", "10vw"), ("margin-left", "66%")],
        leptos_css: "margin-top: 10vw; margin-left: 66%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes position { 75%, 87.4% }",
        properties: &[("margin-top", "25vw"), ("margin-left", "49%")],
        leptos_css: "margin-top: 25vw; margin-left: 49%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-webkit-keyframes position { 87.5%, 99.9% }",
        properties: &[("margin-top", "18vw"), ("margin-left", "58%")],
        leptos_css: "margin-top: 18vw; margin-left: 58%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes position { 0%, 12.4% }",
        properties: &[("margin-top", "10vw"), ("margin-left", "50%")],
        leptos_css: "margin-top: 10vw; margin-left: 50%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes position { 12.5%, 24.9% }",
        properties: &[("margin-top", "22vw"), ("margin-left", "35%")],
        leptos_css: "margin-top: 22vw; margin-left: 35%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes position { 25%, 37.4% }",
        properties: &[("margin-top", "15vw"), ("margin-left", "80%")],
        leptos_css: "margin-top: 15vw; margin-left: 80%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes position { 37.5%, 49.9% }",
        properties: &[("margin-top", "28vw"), ("margin-left", "72%")],
        leptos_css: "margin-top: 28vw; margin-left: 72%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes position { 50%, 62.4% }",
        properties: &[("margin-top", "22vw"), ("margin-left", "37%")],
        leptos_css: "margin-top: 22vw; margin-left: 37%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes position { 62.5%, 74.9% }",
        properties: &[("margin-top", "10vw"), ("margin-left", "66%")],
        leptos_css: "margin-top: 10vw; margin-left: 66%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes position { 75%, 87.4% }",
        properties: &[("margin-top", "25vw"), ("margin-left", "49%")],
        leptos_css: "margin-top: 25vw; margin-left: 49%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-moz-keyframes position { 87.5%, 99.9% }",
        properties: &[("margin-top", "18vw"), ("margin-left", "58%")],
        leptos_css: "margin-top: 18vw; margin-left: 58%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes position { 0%, 12.4% }",
        properties: &[("margin-top", "10vw"), ("margin-left", "50%")],
        leptos_css: "margin-top: 10vw; margin-left: 50%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes position { 12.5%, 24.9% }",
        properties: &[("margin-top", "22vw"), ("margin-left", "35%")],
        leptos_css: "margin-top: 22vw; margin-left: 35%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes position { 25%, 37.4% }",
        properties: &[("margin-top", "15vw"), ("margin-left", "80%")],
        leptos_css: "margin-top: 15vw; margin-left: 80%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes position { 37.5%, 49.9% }",
        properties: &[("margin-top", "28vw"), ("margin-left", "72%")],
        leptos_css: "margin-top: 28vw; margin-left: 72%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes position { 50%, 62.4% }",
        properties: &[("margin-top", "22vw"), ("margin-left", "37%")],
        leptos_css: "margin-top: 22vw; margin-left: 37%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes position { 62.5%, 74.9% }",
        properties: &[("margin-top", "10vw"), ("margin-left", "66%")],
        leptos_css: "margin-top: 10vw; margin-left: 66%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes position { 75%, 87.4% }",
        properties: &[("margin-top", "25vw"), ("margin-left", "49%")],
        leptos_css: "margin-top: 25vw; margin-left: 49%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-o-keyframes position { 87.5%, 99.9% }",
        properties: &[("margin-top", "18vw"), ("margin-left", "58%")],
        leptos_css: "margin-top: 18vw; margin-left: 58%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes position { 0%, 12.4% }",
        properties: &[("margin-top", "10vw"), ("margin-left", "50%")],
        leptos_css: "margin-top: 10vw; margin-left: 50%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes position { 12.5%, 24.9% }",
        properties: &[("margin-top", "22vw"), ("margin-left", "35%")],
        leptos_css: "margin-top: 22vw; margin-left: 35%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes position { 25%, 37.4% }",
        properties: &[("margin-top", "15vw"), ("margin-left", "80%")],
        leptos_css: "margin-top: 15vw; margin-left: 80%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes position { 37.5%, 49.9% }",
        properties: &[("margin-top", "28vw"), ("margin-left", "72%")],
        leptos_css: "margin-top: 28vw; margin-left: 72%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes position { 50%, 62.4% }",
        properties: &[("margin-top", "22vw"), ("margin-left", "37%")],
        leptos_css: "margin-top: 22vw; margin-left: 37%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes position { 62.5%, 74.9% }",
        properties: &[("margin-top", "10vw"), ("margin-left", "66%")],
        leptos_css: "margin-top: 10vw; margin-left: 66%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes position { 75%, 87.4% }",
        properties: &[("margin-top", "25vw"), ("margin-left", "49%")],
        leptos_css: "margin-top: 25vw; margin-left: 49%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
    StyleRule {
        source_path: "app/components/start/start.component.scss",
        selector_path: "@-ms-keyframes position { 87.5%, 99.9% }",
        properties: &[("margin-top", "18vw"), ("margin-left", "58%")],
        leptos_css: "margin-top: 18vw; margin-left: 58%;",
        gpui: GpuiOutcome::NotAWidget {
            feature: "keyframes",
        },
    },
];
