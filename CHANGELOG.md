# Mudanças

O formato segue a ideia de um registro por versão, do mais novo para o mais antigo.

## Ainda sem versão

### Novo

- Núcleo (`fin-core`): banco cifrado por inteiro (SQLCipher) com chave de 256 bits; recusa banco em claro, chave
  errada, programa sem a cifra e arquivo de versão mais nova.
- Ponte (`fin-ffi`) entre o aplicativo e o núcleo.
- Aplicativo (`app`) para Android e Windows com a tela de autoteste do núcleo.
- Teste de higiene do repositório e CI.
