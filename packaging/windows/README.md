# Instalador Windows

O instalador usa Inno Setup 6 e inclui o programa, as ferramentas de linha de comando do MKVToolNix e a biblioteca libmpv. Obtenha as dependências de suas distribuições oficiais, incluindo seus arquivos de licença.

Depois de compilar o programa em modo release, execute no PowerShell:

```powershell
./packaging/windows/build-installer.ps1 `
  -Binary ./target/release/mkvtoolbox-prototipo.exe `
  -MkvToolNixDir 'C:\Program Files\MKVToolNix' `
  -MpvDir 'C:\caminho\para\libmpv' `
  -OutputDir ./target/instalador `
  -Compiler 'C:\caminho\para\ISCC.exe'
```

`MpvDir` deve conter `libmpv-2.dll` e `LICENSE.LGPL`. O resultado será `MKVToolbox-Windows-x86_64-Setup.exe`. O instalador requer privilégios de administrador e mantém o mesmo identificador entre versões, permitindo instalar uma nova versão na mesma pasta.

Antes de publicar, teste a instalação, a atualização e a desinstalação em um Windows limpo e confirme a inclusão de todas as bibliotecas e licenças necessárias. O aplicativo instalado consulta novas Releases ao iniciar e pede confirmação antes de baixar e abrir o instalador da nova versão.
