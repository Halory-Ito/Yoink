import { useState, type FormEvent } from "react";
import { AlertCircle, ArrowRight, KeyRound } from "lucide-react";
import { AppLogo } from "@/components/app-logo";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import type { DownloadsStore } from "../hooks/use-downloads";

export function LoginScreen({ store }: { store: DownloadsStore }) {
  const { t } = useAppTheme();
  const [key, setKey] = useState("");

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    store.login.mutate(key.trim());
  }

  return (
    <div className="grid min-h-dvh place-items-center bg-bg-base p-5">
      <Card className="w-full max-w-md shadow-[var(--shadow-heavy)]">
        <CardHeader className="items-center text-center">
          <AppLogo className="mb-3" />
          <CardTitle className="text-[1.5rem]">{t.loginTitle}</CardTitle>
          <CardDescription>{t.loginDesc}</CardDescription>
        </CardHeader>
        <CardContent>
          <form autoComplete="off" onSubmit={handleSubmit} className="grid gap-4">
            <div className="relative flex items-center">
              <KeyRound className="pointer-events-none absolute left-4 size-4 text-text-secondary" />
              <Input
                required
                type="password"
                aria-label={t.tokenLabel}
                placeholder={t.tokenLabel}
                value={key}
                onChange={(e) => setKey(e.target.value)}
                className="h-12 pl-11"
              />
            </div>
            {store.login.error && (
              <Alert variant="destructive">
                <AlertCircle />
                <AlertDescription>{t.loginError}</AlertDescription>
              </Alert>
            )}
            <Button
              type="submit"
              size="lg"
              disabled={!key.trim() || store.login.isPending}
              className="w-full"
            >
              <span>{t.loginSubmit}</span>
              {store.login.isPending ? <LoadingSpinner /> : <ArrowRight />}
            </Button>
          </form>
        </CardContent>
      </Card>
    </div>
  );
}
