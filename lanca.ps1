<#
Prepara uma versão nova do Gota: compila, troca o instalador, atualiza o código de conferência do site e escreve as novidades.
Quem já tem o Gota só recebe o aviso depois que a pasta "site" for publicada (use -Publicar, ou publique você mesmo).

  .\lanca.ps1 -Versao 1.2.0 -Novidades "Widget de clima", "O player mostra a letra da música"
  .\lanca.ps1 -Versao 1.2.0 -Novidades "..." -Publicar
#>
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Versao, [Parameter(Mandatory)][string[]]$Novidades, [switch]$Publicar)
$ErrorActionPreference = 'Stop'; Set-Location $PSScriptRoot
$utf8 = New-Object Text.UTF8Encoding $false
function Ler($f) { [IO.File]::ReadAllText("$PSScriptRoot\$f", $utf8) }
function Gravar($f, $t) { [IO.File]::WriteAllText("$PSScriptRoot\$f", $t, $utf8) }
function Resumo($f) { (Get-FileHash $f -Algorithm SHA256).Hash.ToLower() }

$aviso = Ler 'site\versao.txt'; $antes = [regex]::Match($aviso, '(?m)^versao=(.+?)\s*$').Groups[1].Value
if ([version]$Versao -le [version]$antes) { throw "A versão $Versao precisa ser maior que a publicada ($antes)." }
$velho = Resumo 'site\Gota-Instalador.exe'
$pagina = Ler 'site\index.html'; if (-not $pagina.Contains($velho)) { throw 'O código de conferência do site não bate com o instalador atual. Corrija o #sha do index.html antes.' }
$cargo = Ler 'Cargo.toml'; $log = Ler 'novidades.txt'
$lista = ($Novidades | ForEach-Object { "- $($_.Trim())" }) -join "`n"; $logNovo = "[$Versao]`n$lista`n`n$log"
try {
    Gravar 'Cargo.toml' ([regex]::Replace($cargo, '(?m)^version = "[^"]+"', "version = `"$Versao`"", 1))
    Gravar 'novidades.txt' $logNovo      # vai dentro do app, que mostra o log depois de atualizar
    # a pasta de compilação precisa ter caminho curto
    if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "$env:TEMP\gota-alvo" }
    $ErrorActionPreference = 'Continue'; cargo build --release --config "target.x86_64-pc-windows-msvc.rustflags=['--remap-path-prefix=$env:USERPROFILE=~']"; $ErrorActionPreference = 'Stop'; if ($LASTEXITCODE) { throw 'A compilação falhou.' }
    $novo = "$env:CARGO_TARGET_DIR\release\gota.exe"; if ((Get-Item $novo).VersionInfo.FileVersion -ne $Versao) { throw 'O executável compilado não é da versão pedida.' }
    # sem o runtime embutido (.cargo\config.toml), o app não abre em PC que não tenha o Visual C++
    $texto = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($novo))
    if ($texto -match '(?i)vcruntime140') { throw 'O executável saiu sem o runtime embutido. Confira se a pasta .cargo está aqui.' }
    if ($texto.Contains($env:USERPROFILE)) { throw 'O executável traz o caminho da sua pasta de usuário, que ficaria público.' }
} catch { Gravar 'Cargo.toml' $cargo; Gravar 'novidades.txt' $log; throw }

$sha = Resumo $novo
Copy-Item $novo 'Gota-Instalador.exe' -Force; Copy-Item $novo 'site\Gota-Instalador.exe' -Force
Gravar 'site\index.html' ($pagina.Replace($velho, $sha).Replace(">$antes</span>", ">$Versao</span>"))
Gravar 'site\versao.txt' "versao=$Versao`nbytes=$((Get-Item $novo).Length)`nsha256=$sha`n`n$logNovo"
"Gota $Versao pronto em site\."
if ($Publicar) { Set-Location site; vercel deploy --prod } else { 'Falta publicar: entre na pasta site e rode  vercel deploy --prod' }
