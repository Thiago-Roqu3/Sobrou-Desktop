# Sobrou Desktop · 0.0.5-beta

Controle de gastos offline em Rust e Slint para Windows 10 e 11 x64. O projeto tem seu próprio Cargo.lock e pode ser compilado fora do repositório Android. O aplicativo não exige conta, conexão, Android Studio ou WebView.

[Instalador para Windows x64](https://github.com/Thiago-Roqu3/Sobrou-Desktop/releases/download/v0.0.5-beta/Sobrou-0.0.5-beta-Setup-x64.exe) · [SHA-512](https://github.com/Thiago-Roqu3/Sobrou-Desktop/releases/download/v0.0.5-beta/Sobrou-0.0.5-beta-Setup-x64.exe.sha512)

## Novidades da 0.0.5-beta

O idioma define a moeda de exibição, inclusive ao seguir o sistema. Português brasileiro usa BRL, inglês usa USD, japonês usa JPY, coreano usa KRW e chinês simplificado usa CNY. Português de Portugal, espanhol, francês, italiano e alemão usam EUR.

Trocar o idioma muda a unidade exibida em todo o histórico. O aplicativo preserva os números e não aplica câmbio. Por exemplo, R$ 100,00 passam a aparecer como $100.00 em inglês. Use uma única moeda para todos os registros. Iene e won aceitam novos valores inteiros. Frações em dados anteriores permanecem visíveis.

Ao bloquear por inatividade, o aplicativo fecha a sessão e limpa os campos da interface, incluindo saldo, limite, pesquisa, filtros e rascunhos. Os testes com dados fictícios verificam a persistência da chave protegida, a recusa de abertura sem a confirmação exigida e a rejeição de alterações em registros desatualizados.

O instalador não tem assinatura Authenticode. Confira o SHA-512 e teste o Windows Hello no seu computador antes de usar dados reais.

## Novidades da 0.0.4-beta

- Em **Resumo**, veja quanto cada categoria aumentou ou diminuiu em reais e em porcentagem. Sem gastos no mês anterior, o aplicativo informa que não há base para a comparação.
- No Windows, ative **Ajustes → Sobre → Buscar atualizações** para consultar as versões públicas do GitHub ao ativar, ao abrir ou desbloquear o app e a cada 12 horas de sessão. A opção vem desligada. A consulta não envia gastos, notas ou saldos. Clique no aviso para abrir a página da versão e baixar o instalador manualmente.

- Abra um gasto e escolha **Duplicar para hoje**. A cópia usa o valor, a nota e a categoria salvos. Alterações ainda não salvas no editor são descartadas. Os filtros permanecem ativos e podem ocultar a cópia.
- **Desfazer** remove a cópia enquanto ela não tiver sido editada. Uma nova duplicação ou exclusão substitui a ação anterior. Desfazer em Ajustes mantém o limite em edição.
- O Resumo informa o valor do mês anterior por categoria junto com a diferença em reais. A porcentagem à direita representa a participação no total do mês selecionado.
- Ao trocar o idioma nos Ajustes, as categorias do editor também mudam imediatamente.

## Novidades da 0.0.2-beta

- Em novas instalações, o idioma acompanha as preferências do Windows. Em Ajustes, escolha um dos dez idiomas ou **Seguir o sistema**. Reinicie o aplicativo após mudar o idioma do Windows. Se nenhum idioma for compatível, o aplicativo usa português do Brasil. A atualização mantém o idioma escolhido anteriormente.
- Em Gastos, use **Hoje** para consultar apenas os lançamentos do dia.
- O Resumo calcula os totais por categoria no banco, sem carregar as notas dos dois meses.
- Na virada do mês, o histórico e o resumo acompanham o mês atual e preservam os períodos personalizados e os meses selecionados manualmente.

## Antes de usar

Esta beta é destinada a Windows 10 e 11 x64. Use dados de teste para validar o Windows Hello no seu computador. O instalador está sem assinatura Authenticode e o Windows pode exibir um aviso de editor desconhecido.

Para conferir o instalador, compare o resultado do PowerShell com o arquivo `.sha512` da mesma versão. A soma verifica a integridade do arquivo. A identidade do editor depende da assinatura digital.

```powershell
Get-FileHash .\Sobrou-0.0.4-beta-Setup-x64.exe -Algorithm SHA512
```

1. Execute o instalador. Ele usa a pasta de programas do usuário e cria um atalho no menu Iniciar.
2. Escolha idioma e tema e informe o limite para o mês corrente. Em português do Brasil, o mínimo é R$ 0,01. Digite `3000` ou `3.000,00` para três mil reais.
3. Use **Novo gasto**. O valor recebe foco, a data começa em hoje e a categoria inicial é Alimentação. Digite `35,90` e pressione Enter para salvar. A nota é opcional.
4. Em **Gastos**, clique em um registro para editar ou excluir. **Desfazer** recupera a última exclusão durante a sessão. Os filtros incluem mês, hoje, últimos 7 ou 30 dias e intervalo inclusivo.
5. Em **Resumo**, navegue entre meses e selecione uma categoria para abrir o histórico. Em **Ajustes**, o botão de salvar grava o limite do mês selecionado. As preferências de aparência e privacidade são salvas ao mudar.

O painel usa o mês atual. O valor diário inclui hoje, despreza a fração de centavo e fica em zero quando o saldo é negativo. Cada mês tem seu próprio limite. O app continua aceitando gastos antes de definir o limite de um novo mês.

| Atalho | Ação |
| --- | --- |
| Ctrl + N | Novo gasto |
| Ctrl + F | Pesquisar nas notas |
| Ctrl + S | Salvar o formulário aberto |
| Ctrl + Z | Desfazer a última exclusão ou duplicação fora do editor |
| Ctrl + 1 a 4 | Início, Gastos, Resumo, Ajustes |
| Esc | Cancelar edição |

## Privacidade e recuperação

- O SQLCipher guarda o banco em `%LOCALAPPDATA%\Sobrou\sobrou.db`. A chave aleatória fica em `sobrou.key`, protegida por DPAPI-NG para o usuário do Windows. A desinstalação preserva essa pasta.
- O bloqueio opcional pede Windows Hello ao abrir e após cerca de cinco minutos sem interação com a janela. Ative apenas se a verificação funcionar no seu Windows. O bloqueio fecha a conexão e descarta edições ainda não salvas. É um controle de acesso à interface. A proteção criptográfica do arquivo depende do perfil do Windows.
- O botão de ocultar valores cobre o Início. O histórico e o resumo continuam exibindo os dados.
- Ainda não há backup, sincronização, importação do banco Android ou recuperação da chave. Perder a chave ou o perfil pode impedir o acesso aos gastos. Copiar apenas o banco não basta para restaurar os dados.

## Compilar

No Windows, use Rust estável com alvo MSVC x64, Visual Studio Build Tools com C++ e Windows SDK, Perl e NASM para OpenSSL. O empacotamento requer NSIS 3. Execute na pasta que contém este Cargo.toml. A primeira compilação baixa dependências.

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\sobrou.exe
makensis installer.nsi
```

Para distribuição assinada, assine primeiro o executável, gere o instalador e assine também o instalador com o certificado do editor. Calcule SHA-512 depois das assinaturas. O licenciamento do código do Sobrou segue em aberto. Os avisos das dependências desta compilação estão em THIRD-PARTY.txt.

No Linux, o modo de desenvolvimento usa senha local de pelo menos oito caracteres para o SQLCipher. Requer compilador C, pkg-config, OpenSSL e Fontconfig de desenvolvimento. O teste de interface usa o renderizador em memória do Slint, sem servidor gráfico.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked
```

## Organização

| Caminho | Responsabilidade |
| --- | --- |
| src/domain.rs | Valores em centavos, datas, limites, alertas e busca |
| src/data.rs e src/schema.sql | Banco local, transações, versão do esquema e validações |
| src/windows.rs | Chave protegida e verificação com Windows Hello |
| src/main.rs e src/app.rs | Sessão, atalhos, bloqueio e ações |
| src/view.rs | Histórico, resumo e segmentos dos gráficos |
| src/locale.rs e locales/ | Fluent, datas e formatação em dez idiomas |
| ui/ e assets/ | Telas Slint, temas e ícones |
| src/tests.rs | Fluxo gráfico automatizado com dados fictícios |
| installer.nsi | Instalação e remoção por usuário |

A referência foi o [Sobrou Android 0.0.5-beta](https://github.com/Thiago-Roqu3/Sobrou/tree/9205e6a). O desktop preserva a ordem das oito categorias, os textos traduzidos, o cálculo inclusivo dos dias e os pontos de alerta de 70% e 100%. Percentuais usam inteiros de 128 bits e são apresentados com duas casas decimais. A interface converte proporções para ponto flutuante apenas para desenhar.

## Validação da beta

Os testes cobrem os exemplos financeiros do Android, valores extremos, datas, traduções, abertura com chave incorreta, transações e o fluxo gráfico com persistência. A 0.0.2-beta inclui um teste de regressão para a virada do mês no histórico e no resumo. O teste de chave incorreta produz mensagens esperadas do SQLCipher.

Para validar a beta no hardware de destino, exercite a instalação, reabertura, atualização, remoção, escala de tela, teclado e bloqueio. Meça inicialização, memória, CPU, fluidez e tempo de registro nesse ambiente.

### Medições locais da 0.0.2-beta

No Windows x64, em cinco execuções da compilação de distribuição sem banco anterior, a mediana até o primeiro estado ocioso da fila de entrada foi 121 ms (118 a 326 ms). A mediana da memória residente foi 30,33 MiB. Cada amostra de três segundos em repouso consumiu de 0 a 15,625 ms de CPU. A medição não inclui desbloqueio nem garante o tempo até a primeira interação visível.

Em três séries de 50 consultas com 10.000 gastos fictícios em memória, a mediana dos tempos médios por mês passou de 6,08 ms para 4,12 ms. As oito categorias retornaram os mesmos totais. O teste mede o acesso e a soma, sem renderização. Para repetir no PowerShell, defina `$env:SOBROU_BENCH = "1"` e execute `cargo test --release --locked summary_matches -- --nocapture`.
