; Unslop — installeur Windows (Inno Setup 6)
; Interface custom : « Unslop » en ASCII sur fond noir, écrit caractère par
; caractère avec des clics de clavier mécaniques, puis les lettres s'allument
; (gris -> blanc) au fur et à mesure de la progression.

#define MyAppName "Unslop"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "Arthur Godart"
#define MyAppURL "https://github.com/Artleboss2/unslop"
#define MyAppExeName "unslop.exe"

[Setup]
AppId={{A7F3C1E2-5B94-4D18-9E20-6C1B7D3A9F45}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}/releases
VersionInfoVersion={#MyAppVersion}.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName} — compilateur de prompts anti-slop
VersionInfoProductName={#MyAppName}
DefaultDirName={autopf}\Unslop
DefaultGroupName=Unslop
DisableProgramGroupPage=yes
DisableWelcomePage=yes
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=Unslop-Setup-{#MyAppVersion}
SetupIconFile=assets\unslop.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
WizardImageFile=assets\wizard-large.bmp
WizardSmallImageFile=assets\wizard-small.bmp
WizardImageStretch=no
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesEnvironment=yes

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "Créer un raccourci sur le Bureau"; GroupDescription: "Raccourcis :"; Flags: unchecked

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\key1.wav"; DestDir: "{tmp}"; Flags: dontcopy
Source: "assets\key2.wav"; DestDir: "{tmp}"; Flags: dontcopy
Source: "assets\key3.wav"; DestDir: "{tmp}"; Flags: dontcopy
Source: "assets\key4.wav"; DestDir: "{tmp}"; Flags: dontcopy
Source: "assets\key5.wav"; DestDir: "{tmp}"; Flags: dontcopy
Source: "assets\key_thock.wav"; DestDir: "{tmp}"; Flags: dontcopy

[Icons]
Name: "{group}\Unslop"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "Compilateur de prompts anti-slop"
Name: "{group}\Désinstaller Unslop"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Unslop"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Lancer Unslop dans un terminal"; Flags: postinstall nowait skipifsilent unchecked

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Check: NeedsAddPath(ExpandConstant('{app}'))

[Code]
const
  SND_ASYNC = $0001;
  SND_NODEFAULT = $0002;
  SND_FILENAME = $00020000;
  WM_SETTINGCHANGE = $001A;
  ART_FONT_SIZE = 12;
  GREY = $00303030;
  LETTER_COUNT = 6;
  TIMER_TYPING = 1;
  TIMER_PROGRESS = 2;

var
  IntroPage: TWizardPage;
  BlackPanel: TPanel;
  StatusLine: TNewStaticText;
  StatusSub: TNewStaticText;
  HintLine: TNewStaticText;
  CaptionLabel: TNewStaticText;
  Progress: TNewProgressBar;
  TypingCallback, ProgressCallback: Longword;
  TypedLetters: Integer;
  LitLetters: Integer;
  ProgressPct: Integer;
  ClickIndex: Integer;
  CellW: Integer;
  CellH: Integer;
  ArtLeft: Integer;
  ArtTop: Integer;
  SoundReady: Boolean;
  ArtBuilt: Boolean;
  Animating: Boolean;

function sndPlaySoundW(pszSound: String; fdwSound: Cardinal): LongBool;
  external 'sndPlaySoundW@winmm.dll stdcall';
function SetTimer(hWnd: Longword; nIDEvent, uElapse, lpTimerFunc: Longword): Longword;
  external 'SetTimer@user32.dll stdcall';
function KillTimer(hWnd: Longword; nIDEvent: Longword): BOOL;
  external 'KillTimer@user32.dll stdcall';

function LetterColumn(Index: Integer): Integer;
begin
  case Index of
    0: Result := 0;
    1: Result := 8;
    2: Result := 16;
    3: Result := 24;
    4: Result := 28;
  else
    Result := 36;
  end;
end;

function LetterWidth(Index: Integer): Integer;
begin
  if Index = 3 then
    Result := 3
  else
    Result := 7;
end;

function Segment(Index, Row: Integer): String;
var
  Art: String;
  Cut, K: Integer;
begin
  case Index of
    0: Art := ' _   _ ~| | | |~| | | |~| |_| |~ \___/ ~       ';
    1: Art := '       ~ _ __  ~| ''_ \ ~| | | |~|_| |_|~       ';
    2: Art := '       ~  ___  ~ / __| ~ \__ \ ~ |___/ ~       ';
    3: Art := ' _ ~| |~| |~| |~|_|~   ';
    4: Art := '       ~  ___  ~ / _ \ ~| (_) |~ \___/ ~       ';
  else
    Art := '       ~ _ __  ~| ''_ \ ~| |_) |~| .__/ ~|_|    ';
  end;

  for K := 1 to Row do
  begin
    Cut := Pos('~', Art);
    if Cut > 0 then
      Art := Copy(Art, Cut + 1, Length(Art));
  end;

  Cut := Pos('~', Art);
  if Cut > 0 then
    Result := Copy(Art, 1, Cut - 1)
  else
    Result := Art;
end;

function MakeLabel(ACaption: String; ALeft, ATop, AWidth: Integer; AColor: TColor): TNewStaticText;
var
  LabelControl: TNewStaticText;
begin
  LabelControl := TNewStaticText.Create(WizardForm);
  LabelControl.Parent := BlackPanel;
  LabelControl.Caption := ACaption;
  LabelControl.AutoSize := False;
  LabelControl.Left := ALeft;
  LabelControl.Top := ATop;
  LabelControl.Width := AWidth;
  LabelControl.Height := CellH + 3;
  LabelControl.Font.Name := 'Consolas';
  LabelControl.Font.Size := ART_FONT_SIZE;
  LabelControl.Font.Style := [fsBold];
  LabelControl.Font.Color := AColor;
  Result := LabelControl;
end;

procedure PlayClick(IsThock: Boolean);
var
  Index: Integer;
  Path: String;
begin
  if not SoundReady then
    Exit;
  if IsThock then
    Path := ExpandConstant('{tmp}\key_thock.wav')
  else
  begin
    Index := (ClickIndex mod 5) + 1;
    ClickIndex := ClickIndex + 1;
    Path := ExpandConstant('{tmp}\key' + IntToStr(Index) + '.wav');
  end;
  sndPlaySoundW(Path, SND_ASYNC or SND_FILENAME or SND_NODEFAULT);
end;

function MeasureCellWidth: Integer;
var
  Ruler: TNewStaticText;
begin
  Ruler := TNewStaticText.Create(WizardForm);
  Ruler.Parent := BlackPanel;
  Ruler.Caption := 'MMMMMMMMMM';
  Ruler.AutoSize := True;
  Ruler.Font.Name := 'Consolas';
  Ruler.Font.Size := ART_FONT_SIZE;
  Ruler.Font.Style := [fsBold];
  Ruler.Visible := False;
  Result := Ruler.Width div 10;
  if Result < 6 then
    Result := 9;
end;

procedure StopTimers;
begin
  if TypingCallback <> 0 then
    KillTimer(0, TIMER_TYPING);
  if ProgressCallback <> 0 then
    KillTimer(0, TIMER_PROGRESS);
  Animating := False;
end;

procedure LightLetter(Index: Integer);
var
  Row, Col: Integer;
begin
  Col := LetterColumn(Index);
  for Row := 0 to 5 do
    MakeLabel(Segment(Index, Row), ArtLeft + Col * CellW, ArtTop + Row * CellH,
      LetterWidth(Index) * CellW + 2, clWhite);
  PlayClick(True);
end;

procedure StartTyping;
begin
  StopTimers;
  TypedLetters := 0;
  LitLetters := 0;
  ProgressPct := 0;
  Progress.Position := 0;
  Animating := True;
  SetTimer(0, TIMER_TYPING, 230, TypingCallback);
end;

procedure StartProgress;
begin
  KillTimer(0, TIMER_TYPING);
  SetTimer(0, TIMER_PROGRESS, 40, ProgressCallback);
end;

procedure TypingTick;
var
  Row: Integer;
begin
  if BlackPanel = nil then
    Exit;
  if not BlackPanel.Visible then
  begin
    StopTimers;
    Exit;
  end;

  if TypedLetters >= LETTER_COUNT then
  begin
    StatusLine.Caption := 'Préparation du paquet Unslop…';
    StartProgress;
    Exit;
  end;

  for Row := 0 to 5 do
    MakeLabel(Segment(TypedLetters, Row), ArtLeft + LetterColumn(TypedLetters) * CellW,
      ArtTop + Row * CellH, LetterWidth(TypedLetters) * CellW + 2, GREY);

  PlayClick(False);
  TypedLetters := TypedLetters + 1;
  Animating := True;
end;

procedure ProgressTick;
begin
  if BlackPanel = nil then
    Exit;
  if not BlackPanel.Visible then
  begin
    StopTimers;
    Exit;
  end;

  ProgressPct := ProgressPct + 2;
  if ProgressPct > 100 then
    ProgressPct := 100;
  Progress.Position := ProgressPct;

  if ProgressPct < 34 then
    StatusLine.Caption := 'Décompression du payload Unslop…'
  else if ProgressPct < 86 then
    StatusLine.Caption := 'Ajout de unslop au PATH utilisateur…'
  else
    StatusLine.Caption := 'Finalisation de l''installation…';

  while (LitLetters < LETTER_COUNT) and (ProgressPct >= (LitLetters + 1) * 100 div LETTER_COUNT) do
  begin
    LightLetter(LitLetters);
    LitLetters := LitLetters + 1;
  end;

  if ProgressPct >= 100 then
  begin
    StopTimers;
    ArtBuilt := True;
    StatusLine.Caption := 'Unslop est prêt.';
    StatusSub.Caption := 'Tape « unslop » dans n''importe quel terminal.';
    HintLine.Caption := 'Clique sur Installer pour finaliser.';
  end;
end;

procedure TypingTimerProc(Arg1, Arg2, Arg3, Arg4: Longword);
begin
  try
    TypingTick;
  except
    StopTimers;
  end;
end;

procedure ProgressTimerProc(Arg1, Arg2, Arg3, Arg4: Longword);
begin
  try
    ProgressTick;
  except
    StopTimers;
  end;
end;

procedure LayoutIntro;
var
  PanelWidth, PanelHeight: Integer;
begin
  BlackPanel.Left := WizardForm.InnerPage.Left;
  BlackPanel.Top := WizardForm.InnerPage.Top;
  BlackPanel.Width := WizardForm.InnerPage.Width;
  BlackPanel.Height := WizardForm.InnerPage.Height;

  PanelWidth := BlackPanel.Width;
  PanelHeight := BlackPanel.Height;

  if not ArtBuilt then
  begin
    CellW := MeasureCellWidth;
    CellH := Round(ART_FONT_SIZE * 1.85);
    ArtLeft := (PanelWidth - 43 * CellW) div 2;
    if ArtLeft < 12 then
      ArtLeft := 12;
    ArtTop := 42;
  end;

  CaptionLabel.Left := ArtLeft;
  CaptionLabel.Top := 14;
  CaptionLabel.Width := PanelWidth - 2 * ArtLeft;
  CaptionLabel.Height := 22;

  StatusLine.Left := ArtLeft;
  StatusLine.Top := ArtTop + 6 * CellH + 22;
  StatusLine.Width := PanelWidth - 2 * ArtLeft;
  StatusLine.Height := 22;

  StatusSub.Left := ArtLeft;
  StatusSub.Top := StatusLine.Top + 22;
  StatusSub.Width := PanelWidth - 2 * ArtLeft;
  StatusSub.Height := 22;

  Progress.Left := ArtLeft;
  Progress.Top := StatusSub.Top + 30;
  Progress.Width := PanelWidth - 2 * ArtLeft;
  if Progress.Width > 420 then
    Progress.Width := 420;
  Progress.Height := 10;

  HintLine.Left := ArtLeft;
  HintLine.Top := Progress.Top + 26;
  HintLine.Width := PanelWidth - 2 * ArtLeft;
  HintLine.Height := 22;

  if HintLine.Top + 24 > PanelHeight then
  begin
    ArtTop := 20;
    StatusLine.Top := ArtTop + 6 * CellH + 14;
    StatusSub.Top := StatusLine.Top + 20;
    Progress.Top := StatusSub.Top + 26;
    HintLine.Top := Progress.Top + 22;
  end;
end;

procedure ShowIntro;
begin
  LayoutIntro;
  BlackPanel.Visible := True;
  BlackPanel.BringToFront;

  if ArtBuilt then
  begin
    StatusLine.Caption := 'Unslop est prêt.';
    StatusSub.Caption := 'Tape « unslop » dans n''importe quel terminal.';
    Progress.Position := 100;
    HintLine.Caption := 'Clique sur Installer pour finaliser.';
    Exit;
  end;

  StatusLine.Caption := 'Initialisation…';
  StatusSub.Caption := 'Écriture du logo avec un clavier mécanique.';
  HintLine.Caption := 'Tu peux cliquer sur Installer à tout moment.';
  StartTyping;
end;

procedure InitializeWizard;
begin
  IntroPage := CreateCustomPage(wpWelcome, 'Unslop',
    'Compilateur de prompts anti-slop — installation');

  BlackPanel := TPanel.Create(WizardForm);
  BlackPanel.Parent := WizardForm;
  BlackPanel.BevelOuter := bvNone;
  BlackPanel.Color := clBlack;
  BlackPanel.Visible := False;
  BlackPanel.Caption := '';

  CaptionLabel := TNewStaticText.Create(WizardForm);
  CaptionLabel.Parent := BlackPanel;
  CaptionLabel.Caption := 'UNSLOP // ANTI-SLOP PROMPT COMPILER';
  CaptionLabel.AutoSize := False;
  CaptionLabel.Font.Name := 'Consolas';
  CaptionLabel.Font.Size := 9;
  CaptionLabel.Font.Color := $00808080;

  StatusLine := TNewStaticText.Create(WizardForm);
  StatusLine.Parent := BlackPanel;
  StatusLine.Caption := '';
  StatusLine.AutoSize := False;
  StatusLine.Font.Name := 'Consolas';
  StatusLine.Font.Size := 10;
  StatusLine.Font.Color := clWhite;

  StatusSub := TNewStaticText.Create(WizardForm);
  StatusSub.Parent := BlackPanel;
  StatusSub.Caption := '';
  StatusSub.AutoSize := False;
  StatusSub.Font.Name := 'Consolas';
  StatusSub.Font.Size := 9;
  StatusSub.Font.Color := $00808080;

  Progress := TNewProgressBar.Create(WizardForm);
  Progress.Parent := BlackPanel;
  Progress.Min := 0;
  Progress.Max := 100;
  Progress.Position := 0;

  HintLine := TNewStaticText.Create(WizardForm);
  HintLine.Parent := BlackPanel;
  HintLine.Caption := '';
  HintLine.AutoSize := False;
  HintLine.Font.Name := 'Consolas';
  HintLine.Font.Size := 9;
  HintLine.Font.Color := $0060C0FF;

  TypingCallback := CreateCallback(@TypingTimerProc);
  ProgressCallback := CreateCallback(@ProgressTimerProc);

  SoundReady := False;
  ArtBuilt := False;
  Animating := False;
  ClickIndex := 0;
  CellW := 9;
  CellH := 22;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = IntroPage.ID then
  begin
    if not SoundReady then
    begin
      try
        ExtractTemporaryFile('key1.wav');
        ExtractTemporaryFile('key2.wav');
        ExtractTemporaryFile('key3.wav');
        ExtractTemporaryFile('key4.wav');
        ExtractTemporaryFile('key5.wav');
        ExtractTemporaryFile('key_thock.wav');
        SoundReady := True;
      except
        SoundReady := False;
      end;
    end;
    ShowIntro;
  end
  else
  begin
    StopTimers;
    if BlackPanel <> nil then
      BlackPanel.Visible := False;
  end;
end;

procedure DeinitializeSetup;
begin
  StopTimers;
end;

function NeedsAddPath(Param: String): Boolean;
var
  PathValue: String;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', PathValue) then
  begin
    Result := True;
    Exit;
  end;
  PathValue := ';' + Uppercase(PathValue) + ';';
  Result := Pos(';' + Uppercase(Param) + ';', PathValue) = 0;
end;

procedure RemoveFromPath(Param: String);
var
  PathValue, Target, Rebuilt: String;
  P: Integer;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', PathValue) then
    Exit;
  Target := ';' + Uppercase(Param) + ';';
  Rebuilt := ';' + PathValue + ';';
  P := Pos(Target, Rebuilt);
  if P = 0 then
    Exit;
  Delete(Rebuilt, P, Length(Target));
  if Copy(Rebuilt, 1, 1) = ';' then
    Delete(Rebuilt, 1, 1);
  if (Length(Rebuilt) > 0) and (Copy(Rebuilt, Length(Rebuilt), 1) = ';') then
    Delete(Rebuilt, Length(Rebuilt), 1);
  RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Rebuilt);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveFromPath(ExpandConstant('{app}'));
end;
