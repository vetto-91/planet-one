@echo off
rem Planet One: installa i dialoghi con IA e le voci, SOLO IN LOCALE (nessun servizio online).
rem Scarica una volta Ollama, il modello di testo e Piper con le voci italiane nella cartella dati
rem del gioco (%LOCALAPPDATA%\planet-one\ai). Dopo, il gioco li avvia e li chiude da solo.
rem Doppio clic su questo file; le domande si confermano con s.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0setup_ai.ps1" -Ollama -Tts
echo.
pause
