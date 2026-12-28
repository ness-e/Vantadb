// Root error boundary (P1-6a).
//
// There was no error boundary anywhere: one thrown render in any lazy surface
// took down the whole window, including the connection UI needed to recover.
// This boundary wraps <App/> in main.tsx. The fallback states the invariant
// ("your data is safe" — the engine lives outside the WebView), offers Reload,
// and offers Copy details (engine + app version, the error, the component
// stack) so a bug report is actionable. Clipboard failure degrades to a
// selectable <pre> — never a second crash inside the crash UI.
import { Component, type ReactNode } from "react";
import { APP_NAME, APP_VERSION } from "../../lib/appInfo";

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
  info: string;
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null, info: "" };

  static getDerivedStateFromError(error: Error): Partial<State> {
    return { error };
  }

  componentDidCatch(error: Error, errorInfo: { componentStack?: string }): void {
    // Cheap, always-available breadcrumb for the log plugin (P1-1b) and the
    // crash record (P1-1c) to pick up.
    console.error(`[${APP_NAME}] uncaught render error:`, error, errorInfo.componentStack);
    this.setState({ info: errorInfo.componentStack ?? "" });
  }

  private diagnostics(): string {
    const { error, info } = this.state;
    return [
      `${APP_NAME} v${APP_VERSION}`,
      `error: ${error?.name ?? "Unknown"}: ${error?.message ?? "n/a"}`,
      `stack: ${error?.stack ?? "n/a"}`,
      `componentStack: ${info || "n/a"}`,
    ].join("\n");
  }

  private async copyDetails(): Promise<void> {
    try {
      await navigator.clipboard.writeText(this.diagnostics());
    } catch {
      // Clipboard unavailable (permissions, non-secure context) — the <pre>
      // below is selectable, so nothing is lost.
    }
  }

  render(): ReactNode {
    if (!this.state.error) return this.props.children;
    return (
      <div
        role="alert"
        className="flex h-screen flex-col items-center justify-center gap-4 bg-background p-8 text-center"
      >
        <div className="font-display text-3xl text-stencil">ALGO SE ROMPIÓ</div>
        <p className="max-w-md text-sm text-muted-foreground">
          La ventana falló al dibujar esta vista. Tus datos están a salvo: el motor vive fuera
          del WebView.
        </p>
        <pre className="max-h-40 max-w-2xl overflow-auto border-2 border-foreground bg-card p-3 text-left font-mono text-xs">
          {this.diagnostics()}
        </pre>
        <div className="flex gap-2">
          <button
            type="button"
            onClick={() => void this.copyDetails()}
            className="press border-2 border-foreground bg-background px-3 py-1.5 text-xs font-semibold"
          >
            Copiar diagnóstico
          </button>
          <button
            type="button"
            onClick={() => window.location.reload()}
            className="border-2 border-foreground bg-neon px-3 py-1.5 text-xs font-bold text-background"
          >
            Recargar
          </button>
        </div>
      </div>
    );
  }
}
