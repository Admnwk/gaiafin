# Instalar o gaiafin

Os arquivos de cada versão ficam na página de releases do repositório. Ao lado deles vem o `SHA256SUMS.txt`, com
a impressão digital (SHA-256) de cada arquivo. Confira antes de instalar: se o número não bate, o arquivo não é o
que saiu daqui.

> As versões `alpha` são para experimentar. Faça backup (Ajustes > Backup dos dados) antes de atualizar.

## Windows (10 ou 11, 64 bits)

1. Baixe `gaiafin-<versão>-windows-x64.zip` e o `SHA256SUMS.txt`.
2. Confira a impressão digital no PowerShell, na pasta do download:

   ```
   Get-FileHash .\gaiafin-<versão>-windows-x64.zip -Algorithm SHA256
   ```

   O número tem de ser o mesmo da linha do arquivo no `SHA256SUMS.txt` (maiúscula ou minúscula tanto faz).
3. Extraia o zip numa pasta sua (por exemplo, `Documentos\gaiafin`) e abra o `gaiafin.exe`. Não há instalador:
   para remover o programa, apague a pasta.
4. O programa ainda não tem assinatura de editor. Na primeira vez, o Windows pode mostrar "O Windows protegeu o
   computador": clique em **Mais informações** e em **Executar assim mesmo**, depois de conferir o SHA-256.

**Onde ficam os dados:** em `%APPDATA%\Os autores do gaiafin\gaiafin`, fora da pasta do programa. Apagar a pasta
do programa ou trocar de versão não apaga os dados. Para usar outra pasta (um pen drive, por exemplo), abra o
programa com a variável de ambiente `GAIAFIN_PASTA` apontando para ela.

## Android (7.0 ou mais novo, processador de 64 bits)

1. Baixe no celular o `gaiafin-<versão>-android-arm64.apk`.
2. Se quiser conferir a impressão digital, baixe também o `SHA256SUMS.txt` e calcule o SHA-256 do APK num
   computador ou num aplicativo de verificação de arquivos.
3. Abra o APK. O Android pede para permitir a instalação vinda do navegador ou do gerenciador de arquivos:
   permita só para esta instalação.
4. Versões novas instalam por cima da anterior e mantêm os dados, desde que venham desta página (todas são
   assinadas com a mesma chave). Um APK assinado com outra chave é recusado pelo Android.

**Onde ficam os dados:** na área privada do aplicativo, que o backup do sistema não copia. Desinstalar o gaiafin
apaga os dados: antes, faça um backup e guarde o arquivo fora do celular.

## Levar os dados de um aparelho para outro

Faça um backup num aparelho (Ajustes > Backup dos dados > **Salvar um backup em outro lugar**), leve o arquivo
`.gfbak` para o outro e, na primeira abertura dele, escolha **Já tenho um backup**. O backup abre com a frase de
recuperação ou com a senha do backup, nunca com o PIN.
