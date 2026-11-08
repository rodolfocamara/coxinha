# Mapa de botão direito do Coxinha

Data: 2026-11-08. Base auditada: `b17592ff8364a1d5a1c8076bb1231deead99b746`.

Recomendação: menus por objeto, com ações compartilhadas com os botões e atalhos existentes. O botão direito deve abrir possibilidades sem executar nada. Campos de texto conservam edição nativa; elementos decorativos não ganham menus artificiais.

Este documento é um levantamento e uma proposta, não uma implementação. Revisão independente de Opus 5.5 Personal em `52e8f61` encontrou 14 achados, tratados nesta revisão documental; as correções não receberam uma segunda revisão do Opus. O “100%” anterior se referia à contagem TSX e não provava cobertura funcional. As superfícies de bibliotecas e do WebView agora são inventariadas separadamente. A cobertura de 100% refere-se ao inventário do código de interface desta base: todos os arquivos TSX de produção, componentes nomeados, renderizador de bloco de reunião, controladores sem DOM, nove páginas de configurações e os blocos incorporados do editor. Não significa que todos os gestos tenham sido executados em todas as versões de Linux, Windows e macOS. Os testes nativos de menus ainda serão necessários quando houver implementação.

## 1. O que existe hoje

| Evidência no código | Consequência |
| --- | --- |
| Nenhum `onContextMenu`, listener `contextmenu` ou componente de menu contextual em `src`; nenhum tratamento correspondente próprio no backend | As telas não oferecem menu de domínio pelo botão direito. O que o WebView ou uma dependência permite não é um contrato consistente do Coxinha. |
| `NoteActionsMenu` é aberto pelo botão de reticências e atalho, ancorado naquele botão | Já há ações de nota reutilizáveis, mas não abertura na posição do mouse. |
| `BoardCanvas` usa React Flow, sem callbacks contextuais de painel, nó ou aresta | Falta distinguir fundo, nota, atividade, área e dependência. A seleção do Workspace é única; não existe multisseleção funcional de domínio. |
| React Flow instalado: `panOnDrag=true`; filtro de `@xyflow/system` só admite botão 2 quando incluído explicitamente em um array | O arraste com botão direito não é um gesto de pan configurado hoje. Recomendo reservá-lo ao menu e manter pan atual; botão do meio pode continuar disponível. |
| `NoteEditor.focusEditorOnDeadSpace` trata `mousedown` sem verificar `button` | Pode mudar o cursor ao pressionar botão direito no espaço do editor. A implementação deve ignorar botões secundários antes de abrir menus. Não foi reproduzido como perda de texto. |
| `CanvasTextEditor`, `PersonCombobox` e `SettingsFilter` têm `onMouseDown.preventDefault` para preservar foco | Precisam de guarda para não prejudicar menu nativo, seleção e invocação por teclado. |
| `useGridCreate`, arraste e redimensionamento da janela já exigem botão primário | Não reutilizar esses gestos para executar criação ou resize com botão direito. |
| `useRemoveShortcut` manda nota/atividade para lixeira; `removeFromBoard` apenas tira o item; remover área pelo painel não usa o mesmo undo do atalho | O menu deve distinguir remoção de cartão e lixeira de nota, compartilhando um comando com undo explícito. Não encaminhar “Remover do quadro” ao atalho Delete. |
| `ParticipantsSheet.copyInvitees` grava candidatos da agenda na gravação, não no clipboard | “Usar convidados como candidatos” e “Copiar convidados para a área de transferência” são funções diferentes; a segunda exige adaptação. |
| `tray.rs` já tem menu nativo: Abrir, Nova nota, Configurações, Sair | Preservar esse menu. Fechar janela esconde na bandeja; Sair passa pelo protocolo de salvamento. |
| Notas copiam `coxinha://notes/{id}`; router usa histórico em memória | Copiar essa string existe; abrir links de nota vindos de fora não está garantido. Links de reunião, pessoa, item e instante exigem contrato próprio. Não oferecer “nova aba” ou “nova janela” como se já existissem. |

Fontes principais: [rotas](../../src/router.tsx), [quadro](../../src/features/board/BoardCanvas.tsx), [ações do Workspace](../../src/features/workspace/useWorkspace.ts), [menu de notas](../../src/features/notes/NoteActionsMenu.tsx), [editor](../../src/features/notes/NoteEditor.tsx), [ações de reunião](../../src/features/meetingsHub/useMeetingActions.ts), [serviços de reunião](../../src/features/meetings/library.ts), [anexos](../../src/features/items/items.ts), [configurações](../../src/features/settings/settingsIndex.ts), [atalhos e camadas](../../src/lib/shortcuts/registry.ts), [bandeja](../../src-tauri/src/tray.rs).

### Correções da revisão independente

Os 14 achados foram aceitos após leitura das fontes. Principais evidências adicionais: `library/commands.rs` confirma que identificar sempre lembra a voz; `SpeakerCard.confirm` pode criar pessoa; `Sheet` usa Dialog modal; `MeetingCard` lê fixtures; `removeItem` apaga arestas incidentes; `ColoredNoteEditor` é retornado antes do frame/overlay; wry 0.54.4 inicializa WebView2 com menu contextual habilitado. Não houve execução de gesto real no WebView nesta revisão: presença/configuração foi inferida desses fontes.

## 2. Regra única de interação

1. O alvo é o objeto sob o ponteiro, não a seleção anterior. Um clique secundário no item B nunca deve executar uma ação sobre A. Abrir o menu não abre editor, reproduz áudio, inicia captura, arrasta, altera campos ou envia resposta.
2. Precedência: campo editável → texto selecionado → link/anexo/mídia → objeto específico → superfície vazia. O alvo mais específico vence. Não abrir menu da reunião ao clicar no anexo; não abrir menu do quadro ao clicar na dependência.
3. Em texto selecionado, manter Copiar e ações da seleção. Não mover o cursor ou perder a seleção. Dentro de input, textarea e contenteditable, manter Recortar, Copiar, Colar, Selecionar tudo, Desfazer/Refazer e correção ortográfica conforme o sistema e o editor permitem. Formatação rica usa comandos do editor.
4. Menu abre no ponto do clique, reposicionado para caber na janela. Pelo teclado, abre junto ao elemento focado com `Shift+F10` ou tecla Menu. Não é uma janela nem cria uma entrada no histórico. Fundo do canvas e horário vazio precisam de um equivalente focável/visível de teclado. No macOS, Ctrl+clique também é botão secundário mesmo com `button === 0`; guardas de drag/criação/resize devem rejeitar esse gesto.
5. Setas, Home/End, busca por letra, Enter, submenus e Escape funcionam; Escape fecha só a camada superior. Fechamento devolve foco ao alvo que ainda existe. Selecionar uma ação fecha o menu antes de abrir um sheet. Menu dentro de sheet permanece na camada modal ativa. `Sheet` usa Radix Dialog modal: menu portado isoladamente para `body` pode ficar fora da camada de ponteiro/foco; usar integração de DismissableLayer ou portal dentro do `Dialog.Content`.
6. Um único resolvedor do evento `contextmenu` na raiz decide entre menu de domínio, menu nativo preservado ou nenhum menu (N04). A supressão é seletiva, não um bloqueio cego do menu em inputs. Botão direito não deve disparar o `onClick` primário. Fechar por clique externo não deve acionar o objeto debaixo inadvertidamente. Não criar dois menus sobrepostos. Se não há alvo, texto selecionado ou edição/mídia nativa aplicável, suprimir o menu genérico do WebView, incluindo Recarregar.
7. Ação sem recurso aplicável some; ação temporariamente indisponível fica desabilitada com motivo. Revalidar ID, estado, permissões e existência do arquivo ao executar. Não usar objeto fechado sobre dados antigos.
8. Destrutivas ficam no fim, separadas, com nome concreto: “Remover do quadro”, “Mover nota para a lixeira”, “Mover cópia do anexo para a lixeira”, “Revogar amostra”. Não usar “Excluir” para quatro efeitos diferentes.
9. Manter as proteções existentes: desfazer da nota e remoção do quadro, confirmação de anexo e revogação, motivo da memória de voz, composição e revisão antes de enviar resposta do Outlook, protocolo de Quit. Botão direito não contorna essas etapas.
10. Até sete ações no primeiro nível; o restante em grupos como Organizar, Copiar e Mais. Menus repetidos de um objeto usam a mesma fonte de comandos, disponibilidade, atalhos, erros e traduções. Os botões visíveis continuam disponíveis para toque e descoberta.
11. Loading sem objeto, esqueletos, ícones decorativos, bordas de resize, barras de progresso e botões comuns não recebem menus próprios. Texto de erro e diagnóstico continua selecionável e copiável.
12. Não registrar conteúdo copiado, trechos de transcrição, nomes de arquivos ou dados de pessoas em telemetria de menu. Isso é um requisito de implementação, não motivo para bloquear a cópia local pelo usuário.

## 3. Catálogo de menus por alvo

Legenda: **E** = a função já existe e pode ser reutilizada; **A** = montagem/adaptação nova sobre dados ou funções existentes; **N** = capacidade nova, exige implementação além do menu. A classificação vale por ação, não significa que o menu já exista. IDs abaixo ligam as tabelas ao inventário completo.

### Shell, início e navegação

| ID / alvo | Ações sugeridas | Condições e limites |
| --- | --- | --- |
| G01 · área vazia da barra da janela / marca | Minimizar **E**; Maximizar/Restaurar **E**; Ocultar na bandeja **E**; Sair **E** | Só na barra, não no botão Gravar ou na pesquisa. “Ocultar” usa close; “Sair” usa protocolo de exit, não `process.exit` direto. Menu de sistema nativo só se houver integração suportada. |
| G02 · item da navegação | Abrir seção **E**; Mostrar atalhos **E** | Menu opcional e curto. Não prometer abrir em aba/janela. Pesquisa abre a paleta; gravação não herda navegação. |
| G03 · campo de busca global / filtro local | Menu de edição de texto nativo; Limpar pesquisa **A** quando houver texto | Na barra global que é botão, apenas Abrir pesquisa **E**, sem fingir input. No popover, preservar cursor, composição e foco. |
| G04 · resultado da busca | Nota → W03; sessão/gravação → M01; evento Outlook → M02; trecho → T01; pessoa → P01; Copiar título **A** | Ação/comando: Executar **E**, sem exclusão. Destino/configuração: Abrir **E**. Menu usa `view` e ID do resultado; abrir não o escolhe nem remove. |
| H01 · reunião na Hoje, Agenda, Agora/Próximas e A revisar | Abrir reunião **E**; Preparar notas **E**; Gravar **E**; Recuperar/Transcrever **E**; demais de M01 | Cada ação só no estado apropriado. Um grupo de cinco falhas não tem um ID único de reunião: menu do grupo abre revisão; menu de cada item usa seu ID. |
| H02 · nota recente / cartão ou área na prévia do Workspace | Abrir nota/quadro **E**; Mostrar no quadro **A**; ações W02–W05 | Não editar progresso a partir de um thumbnail sem objeto resolvido. Prévia inteira: Abrir Workspace e Ajustar visão **A**, sem modificar dados. |
| H03 · gráfico da semana / dia / total | Ver reuniões do dia/período **A**; Copiar resumo do período **A** | Abrir filtro real do calendário; copiar números da mesma fonte dos totais. Sem “Exportar relatório” até existir formato/fluxo. Saudação e moldura dos painéis: sem menu. |

### Workspace e notas

| ID / alvo | Ações sugeridas | Condições e limites |
| --- | --- | --- |
| W01 · fundo vazio do quadro | Nova nota aqui **A**; Nova atividade aqui **A**; Nova área aqui **A**; Ajustar todos à tela **E**; Zoom 100% **E**; Mostrar painel de notas **E** | Nota já aceita coordenada; atividade e área precisam recebê-la. Converter posição da janela em coordenada do canvas. “Colar item” e “Selecionar tudo” são **N**, não existem como domínio hoje. |
| W02 · atividade no quadro | Abrir **E**; Progresso → 0/25/50/75/100% **A**; Mover para área/Retirar **E**; Dependências **E**; Frente/Trás **E**; Transformar em nota **E**; Remover este cartão do quadro **A** | Alvo é `itemId`, não `noteId`: uma nota pode ter vários cartões. `removeItem` remove também arestas incidentes; adaptação de undo deve restaurar cartão e essas arestas, mantendo outras edições. Não chamar Delete/useRemoveShortcut (seleção + lixeira). Progresso usa `patch`; duplicar atividade com nota/vínculos é **N**. |
| W03 · nota no quadro / nota fora do quadro | Abrir **E**; Colocar no quadro/Mostrar no quadro **A**; Transformar em atividade **E** quando no quadro; Copiar link **E**; Copiar conteúdo **A**; Duplicar nota **E**; Mover nota para lixeira **E** | Nota fora do quadro não oferece remoção de item ou geometria. Duplicar nota não significa duplicar cartão/área/dependências. Ações de leitura precisam de conteúdo carregado. |
| W04 · área no quadro | Renomear **E**; Cor **E**; Ajustar área à tela **A**; Frente/Trás **E**; Propriedades **E**; Remover área, mantendo itens **A** | Unificar o undo hoje diferente entre painel e atalho. Remover área solta os filhos; não apagar notas/atividades. Selecionar todos os filhos, recolher e duplicar grupo são **N**. Progresso da área é calculado, não editável manualmente. |
| W05 · dependência / conexão | Abrir origem **A**; Abrir destino **A**; Remover dependência **E** | Só conecta itens com nota e pelo menos uma atividade; áreas não conectam. “Inverter direção” **N** requer validação; não prometer detecção de ciclos inexistente. Alça de conexão e resize não ganham menu próprio. |
| W06 · linha na gaveta de notas / lista de itens do quadro | Usar W03 para nota solta e W02/W03/W04 para item no quadro; Mostrar/centralizar no quadro **E** | Alvo é a linha clicada, não a nota aberta. Título é texto copiável. Campo de busca usa G03; recolher gaveta é comando normal. |
| W07 · checklist no editor / atividade vinculada | Concluir/Reabrir item **E**; Criar atividade deste item **A**; Abrir atividade vinculada **A**; Copiar texto **A** | O overlay BlockNote existe no editor normal. `taskToActivity`/`linkedTask` dependem do item selecionado: antes do menu, adaptar para receber `sourceItemId` e identidade da tarefa. Não confiar em seleção React imediatamente após setState. Editor colorido não tem esse overlay: W13. No cartão, checklist é prévia. |
| W08 · propriedades da atividade/nota/área | Usar menu do objeto no cabeçalho; Copiar caminho relativo da nota **A**; Abrir reunião de origem **E**; Expandir/Recolher editor **E** | Título/cor/área/números usam controle normal; progresso tem também valor preciso via ação **A**. Não inserir menu cheio em cada label, slider ou botão de tipo. |
| W09 · minimapa e controles de zoom | Ajustar todos à tela **E**; Zoom 100% **E**; Focar seleção atual **A** quando existir | Mesmo menu de visão, sem criação de nota no espaço do minimapa. Não mudar escala ao só abrir menu. |
| W10 · cabeçalho / espaço não editável da nota BlockNote | Copiar link **E**; Copiar conteúdo Markdown **E**; Duplicar **E**; Fonte/tamanho/largura **E**; Mover para lixeira **E**; Desfazer **E** | Ações do menu de reticências só no ramo EditorInner/BlockNote. Nota de reunião embedded conserva restrição de duplicar/excluir. Ramo de nota colorida retorna antes de montar esse frame: W13, não reutilização pronta. Erro de save não perde buffer. |
| W11 · backlink, tag, link interno ou externo renderizado | Backlink → Abrir **E**, Copiar título/link **A**; tag → Copiar/Buscar texto da tag **A**; link renderizado → Abrir **E**, Copiar endereço **A** | Só se o link existir como alvo real. Tiptap colorido desativa link; rawInline com Markdown de link é texto preservado e usa W13. Busca de tag é textual. URLs asset/loopback/caminhos internos não são links compartilháveis. |
| W12 · erro de nota / recuperação / estado de save | Tentar novamente **E**; Copiar texto retido **E**; Copiar detalhes/caminho do diagnóstico **A**; Abrir configuração de arquivos **E**; Exportar recuperação do quadro **E** quando aplicável | Não oferecer Recarregar salvo/Descartar buffer como ação rápida sem o fluxo já existente. Sem objeto válido, não mostrar Duplicar ou Lixeira. Skeleton: nenhum menu. |

### Edição rica, todos os contextos

Estes alvos incluem editor normal BlockNote e editor colorido Tiptap. Não se deve instalar um segundo editor nem perder o round-trip Markdown. A seleção do editor tem prioridade sobre a nota inteira.

| ID / alvo | Ações sugeridas | Estado atual / trabalho necessário |
| --- | --- | --- |
| E01 · texto selecionado / posição de edição | Edição nativa; negrito/itálico/código/link; copiar como texto/Markdown **A** | Comandos de edição dependem do schema. Não exibir ação de seleção quando ela está vazia; restaurar seleção antes do comando. |
| E02 · parágrafo, título, citação e separador BlockNote | Transformar tipo **E**; Remover bloco **E**; Inserir antes/depois **A**; Duplicar/Copiar bloco **A** | Comandos já presentes no slash/BlockTypeSelect/SideMenu não precisam de outra implementação. Menu contextual só adapta acesso quando útil. Separador não tem formatação textual. Link estável para bloco é **N**. Não expor cor/alinhamento que o save atual perde. |
| E03 · lista simples, numerada, checklist ou recolhível BlockNote | Converter tipo **E**; Concluir/Reabrir **E**; Expandir/Recolher **E**; Recuar/Avançar **E**; ações de cópia **A** | Reutilizar controles da biblioteca, sem menu concorrente sobre eles. W07 exige adaptação de identidade para criar/abrir atividade. No Tiptap colorido usar W13 e só tipos suportados. |
| E04 · bloco de código BlockNote | Copiar código **A**; Idioma **A** quando disponível e persistido; Remover bloco **E**; Duplicar **A** | Sem Executar código. Copiar preserva espaços; idioma precisa sobreviver ao round-trip. Menu de biblioteca segue L01/L03, sem menu adicional por cima. |
| E05 · tabela / linha / coluna / célula BlockNote | Inserir/remover linha/coluna **E**; Alternar cabeçalho **E** na UI; Copiar célula/linha/tabela **A** | As alças e menus de tabela já existem (L05). Não oferecer mesclar/dividir ou cores no menu de domínio enquanto não houver persistência fiel. Cabeçalho só entra no menu de domínio após teste do tipo exato no round-trip; UI existente não prova armazenamento. Tiptap colorido não tem tabela editável. |
| E06 · imagem no BlockNote | Prévia **E**; Remover bloco **E**; Baixar pela UI da biblioteca **E**; Copiar endereço/caminho local **A**; Duplicar bloco **A** | Legenda/renomear/substituir já existem na barra da biblioteca, mas legenda perde vínculo com imagem no Markdown: não recomendar esse comando no menu do app até corrigir persistência. Download/abertura precisam smoke em Tauri; E significa UI presente, não aceitação nativa concluída. Bitmap no clipboard **N**. Logo/avatar não são conteúdo. |
| E07 · arquivo incorporado no BlockNote | Prévia/Baixar/Remover bloco **E** pela biblioteca; Mostrar na pasta **A**; Copiar nome **A** | Renomear/substituir são UI existente da biblioteca, sujeitos a validação de round-trip/transporte. Não equivale a ItemFiles. Remover bloco não deve excluir arquivo compartilhado. Integração de abrir/baixar no WebView ainda exige teste real. |
| E08 · áudio/vídeo incorporado no BlockNote | Controles nativos **E**; Prévia/Baixar/Remover bloco **E** pela biblioteca; Copiar nome/endereço local **A**; Abrir por comando do app **A** | Velocidade é adaptação sobre player; preservar posição. Ações da biblioteca são presença em código, não garantia de transporte em Tauri; validar com arquivo real controlado. Não exportar URL temporária como pública. |
| E09 · bloco meeting de demonstração | Nenhum menu funcional de reunião nesta entrega; política Z00 | MeetingCard lê fixtures, inserção por slash não é usada na produção e save Markdown não preserva o bloco. Permanece no inventário por ser importado no schema, mas fora do escopo funcional até haver dados reais e persistência. Não oferecer abrir/copiar/remover reunião real sobre ele. |

Os 14 tipos padrão do BlockNote instalado estão contemplados: `audio`, `bulletListItem`, `checkListItem`, `codeBlock`, `divider`, `file`, `heading`, `image`, `numberedListItem`, `paragraph`, `quote`, `table`, `toggleListItem`, `video`; mais `meeting`, extensão do app. Fonte: `@blocknote/core/src/blocks/defaultBlocks.ts` instalado e `NoteEditor.tsx`. O editor colorido registra um conjunto menor: só mostrar o que ele realmente consegue persistir.

### Superfícies fornecidas pelas bibliotecas

Essas superfícies já fazem parte da interface embora seus componentes não estejam em `src/**/*.tsx`. O menu do app não deve abrir por cima da UI ativa da biblioteca. E é presença do comando/UI, não garantia de persistência ou transporte do arquivo.

| ID / alvo | Funções já existentes / proposta | Regra de convivência e persistência |
| --- | --- | --- |
| L01 · BlockNote SideMenu / alça / DragHandleMenu | Arrastar/adicionar bloco; Remover; Cores; Cabeçalhos de tabela **E** | Preservar alça e menu; remoção não vira lixeira da nota. Cores e propriedades não preservadas pelo Markdown não entram no menu do domínio. |
| L02 · BlockNote slash / sugestão de blocos | Inserir/transformar tipos suportados **E** | Navegação/seleção pertencem à lista da biblioteca; sem novo menu em cada opção. meeting é fixture, não ação funcional. |
| L03 · BlockNote FormattingToolbar | Tipo, estilos, alinhamento, cores, indentação, link; botões condicionais de tabela/arquivo **E** | Preservar seleção. Não duplicar barra no contexto; apenas expor comandos que sobrevivem ao formato salvo. Comentários só se extensão estiver realmente habilitada; não são recurso configurado pelo app atual. |
| L04 · BlockNote LinkToolbar / EditLinkMenu | Abrir/editar/remover link **E** | Só links renderizados no BlockNote; Tiptap colorido não tem esse alvo. Clipboard do endereço é adaptação **A**. |
| L05 · BlockNote TableHandles / TableCellMenu / ExtendButton | Adicionar/remover linha/coluna, cabeçalhos, expandir tabela; menus de célula/cor/mesclar/dividir condicionais **E** | Não recomendar mescla/cor no domínio sem persistência fiel; teste específico antes de expor cabeçalho do tipo escolhido. |
| L06 · BlockNote FilePanel / barra contextual de mídia | Upload/URL, prévia, baixar, renomear, substituir, legenda e remover **E**, conforme tipo | Transporte Tauri e round-trip precisam validação. Legenda volta como parágrafo separado: não oferecer como propriedade persistente no menu do app. Remover bloco não apaga anexo físico compartilhado. |
| L07 · BlockNote EmojiPicker | Selecionar/filtrar emoji **E** quando extensão padrão disponível | Menu de sugestão próprio, não um objeto de domínio; não abrir segundo menu nem capturar composição. |
| L08 · React Flow MiniMap / Handle / NodeResizer / BaseEdge | Minimapa → W09; dependência → W05; alças de conexão/resize sem menu próprio | Nó/aresta ganha ação pelo ID lógico; alça não dispara comando do item nem gesto secundário. |
| L09 · Radix Select.Content / opção / scroll e Dialog.Content | Opções e controles nativos da primitiva **E**; objetos dentro do Dialog herdam domínio | Não sobrepor menu no Select aberto. ContextMenu precisa participar da pilha de foco/ponteiro modal ou portar para dentro de Dialog.Content. |

O save do editor BlockNote usa `blocksToMarkdownLossy`. Experimento isolado nesta revisão confirmou: cor/alinhamento de parágrafo somem ao reabrir; legenda de imagem vira parágrafo separado, sem propriedade `caption`. A mescla de células não tem representação fiel no GFM atual e não deve ser oferecida como recurso persistente sem teste. O Tiptap colorido usa outro caminho e preserva sua marcação de cor, mas não ganha automaticamente imagem/tabela/link. Essas são limitações existentes, não regressões causadas pelo futuro menu.

### Reuniões e calendário

| ID / alvo | Ações sugeridas | Condições e limites |
| --- | --- | --- |
| M01 · reunião em qualquer lista, bloco, mês, peek ou página | Abrir **E**; Notas/Preparar notas **E**; Gravar **E**; Recuperar interrompida **E**; Transcrever/Reprocessar **E**; Renomear sessão local **E**; Marcar útil/não útil/Limpar marca **A**; Copiar título/horário **A** | Menu é composto por estado e tipo, detalhados na matriz abaixo. Não há exclusão de sessão/gravação na API atual. Arquivar, duplicar reunião e apagar áudio são **N**, não itens da primeira versão. |
| M02 · convite/evento Outlook | Entrar **E**; Abrir Outlook **E**; Preparar notas **E**; Gravar **E**; Responder… **E**; Categoria… **E**; Copiar título/local/convidados **A** | Um item Responder… abre compor → revisar → enviar. Se houver pré-preenchimento futuro, começar na ocorrência, não na série, e preservar notify/proposta de horário. notify=false ainda grava no Graph. Renomear sessão local não renomeia convite remoto; respeitar cancelado/finalizado/read-only. |
| M03 · horário vazio / dia vazio no calendário | Nova reunião neste horário **A**; Nova reunião neste dia **A**; Ver dia **A**; Ir para hoje **E** | Dia/semana já criam pela grade com intervalo; mês precisa adaptar ação. Data/fuso vêm da célula clicada. Não gravar por abrir esse menu. |
| M04 · mini calendário / cabeçalho de data / fuso | Abrir dia **E**; Ir para hoje **E**; Copiar data/horário com fuso **A**; Configurar fusos **E** | Cabeçalho de fuso não altera horário da reunião. Se copiar, incluir offset ou nome do fuso para evitar ambiguidade. |
| M05 · filtros de categoria / chip de categoria | Mostrar só esta categoria **A**; Limpar filtros **A**; Copiar nome **A**; no evento, Alterar categoria **E** | Filtro de visualização é local; alterar categoria do evento grava no Outlook. Nomear as duas ações distintamente. Não criar/remover categoria remota pela linha de filtro. |
| M06 · faixa de sinais, resultado e marca da reunião | Abrir Transcrição/Pessoas/Arquivos/Atividades **A**; ações da marca de M01; Copiar resultado **A** | Respeitar o significado do ícone sob o ponteiro. Síntese gerada não decide marca de utilidade. Se o dado não existe, não inventar navegação vazia. |
| M07 · vínculo entre gravação e evento | Revisar candidatos **E**; Associar selecionado **E**; Não é esta reunião **E**; Abrir candidato **A** | Reutilizar confirmação por IDs. Desvincular vínculo já aceito é **N** até existir comando suportado. Não associar automaticamente ao abrir menu. |
| M08 · título e metadados / convite | Copiar título, local, organizador, mensagem do convite **A**; Renomear sessão local **E**; Abrir no Outlook **E** | Título editável e inputs conservam edição nativa. Copiar convite usa texto limpo já mostrado, não boilerplate/HTML executável. |
| M09 · conexão/sincronização Outlook | Sincronizar agora **E**; Abrir configurações **E**; Reconectar **E**; Copiar estado **A** | Desconectar abre fluxo explícito de configurações. Não solicitar autenticação nem desconectar só por botão direito. |

#### Matriz de reunião

| Situação | Mostrar | Ocultar/desabilitar |
| --- | --- | --- |
| Apenas evento Outlook, sem sessão | Abrir evento, preparar notas, abrir Outlook, responder/categoria se permitido, entrar se disponível, gravar se permitido | Renomear sessão inexistente; transcrever sem áudio; propriedades de gravação; lixeira de nota inexistente |
| Sessão planejada local, sem captura | Abrir, notas, renomear, copiar, gravar quando dispositivos/estado permitirem | Reprocessar, recuperar, exportar áudio |
| Gravação ativa desta reunião | Abrir, notas, controles de R01, copiar metadados | Iniciar segunda captura, recuperar, apagar, reprocessar arquivos em escrita |
| Outra reunião está sendo gravada | Abrir, preparar notas e leitura | Iniciar captura simples; troca precisa do fluxo explícito existente, nunca parar a anterior silenciosamente |
| Interrompida, arquivos recuperáveis | Recuperar…, abrir notas, informações | Transcrever até recuperação/validação conforme estado do backend |
| Encerrada, áudio pronto, sem transcrição ou com falha | Transcrever/Tentar novamente, abrir áudio e notas, renomear sessão, marca aplicável | Repetir job enquanto busy; recuperar sem interrupção |
| Processando/validando/parando | Abrir e acompanhar, notas, copiar estado | Repetir comando em voo; Cancelar processamento só se um comando novo for implementado |
| Transcrita | Abrir transcrição/pessoas/notas, reprocessar com configuração, gerar resumo se configurado, marca | Reprocessar sem áudio/configuração ou enquanto ocupado |
| Evento cancelado, conta desconectada, calendário read-only ou resposta indisponível | Ações locais e cópia que ainda funcionem | Escritas remotas que o detalhe não permite; explicar reconexão/read-only |
| Nenhum objeto carregado / apagado externamente | Recarregar; copiar erro seguro | Ações de domínio com ID inválido |

### Transcrição, áudio e gravação

| ID / alvo | Ações sugeridas | Condições e limites |
| --- | --- | --- |
| T01 · trecho/linha da transcrição | Copiar trecho **A**; Copiar com pessoa e horário **A**; Ir para este instante **E**; Ouvir a partir daqui **A**; Corrigir texto **E**; Ver original **E**; Abrir revisão de voz **A** | onSeek posiciona, não inicia reprodução. Seleção parcial copia só seleção. Link de instante **N** exige roteamento/job. Identificação deve abrir o fluxo atual que informa aprendizado de voz (P03), nunca confirmar pessoa direto. |
| T02 · pessoa/grupo na transcrição / SpeakerLanes | Ir para primeira fala **E**; Abrir revisão de identificação **A**; Abrir pessoa confirmada **A**; Copiar nome/falas **A** | Confirmar identificação no backend também ensina a voz quando o processamento de memória ocorrer. Convidado sem cadastro pode criar pessoa antes de confirmar. Abrir revisão não grava nem aprende; confirmar segue SpeakerCard com origem/motivo e aviso desse efeito. Selecionar trechos é um caminho adicional, não o único aprendizado. |
| T03 · documento da transcrição / seletor de versão | Buscar nesta transcrição **E**; Copiar tudo como texto/Markdown **A**; Ver processamento **E**; Reprocessar **E** | Exportar TXT/SRT/VTT **N**. Versão é a visível; ações não devem editar/citar outra versão. `Select` aberto conserva interação de lista. |
| T04 · resumo, ações sugeridas e título sugerido | Copiar resumo **A**; Gerar/Regenerar **E**; Abrir configuração de resumos **E**; Desfazer título sugerido **E** | Criar atividade a partir de ação do resumo **N** precisa adaptar proveniência e deduplicação. Não transformar sugestão em tarefa sem escolha. Busy impede duplicação de geração. |
| T05 · player conjunto / player individual / régua de áudio | Reproduzir/Pausar **E**; Posição atual **E**; Volume **E**; Faixas separadas **E**; Copiar tempo **A**; Velocidade **A** após sincronizar todas as faixas | Preservar menu nativo de `<audio>` quando necessário. Exportar áudio/trecho, baixar WAV e abrir caminho de loopback são **N**. Pausar playback não pausa gravação. |
| T06 · transcrição ao vivo | Pausar/Retomar transcrição **E**; Copiar texto já disponível **A**; Abrir reunião **A**; Ver estado **A** | Distinguir de pausar captura. Texto parcial ainda pode ser substituído; rotular “texto atual”. Sem correção da versão final antes de existir. |
| R01 · barra de gravação / badge ao vivo | Abrir reunião **E**; Pausar/Retomar gravação **E**; Parar e salvar **E**; Pausar/Retomar transcrição ao vivo **E**; Abrir dispositivos **E** | Não trocar dispositivo durante captura se o backend não suporta. Parar segue `stopCapture`, aguarda flush e erros. Gravar usa `startCapture`/`toggleCapture`, nunca `library.start` avulso. Medidor não tem menu próprio. |
| R02 · aviso de chamada detectada | Gravar esta chamada **E**; Ver detalhes/convite **E**; Ignorar esta ocorrência **E**; Abrir configuração de detecção **E** | “Nunca detectar este aplicativo” **N** exige preferência e política. Ignorar não silencia para sempre nem desliga auto-record. Handy não vira alvo de menu por suposição. |
| R03 · aviso de fim/silêncio/countdown / nova chamada durante captura | Parar agora **E**; Continuar gravando **E**; Mesma reunião **E**; Nova gravação **E**, conforme o aviso | Não resetar relógio, política ou identidade ao abrir menu. Cada aviso mostra apenas ações válidas do backend e mantém os botões atuais. |
| R04 · processamento em segundo plano / falha de captura / gravação encerrada | Abrir reunião **E**; Ver processamento **E**; Revisar interrompida **E**; Dispensar aviso **E**; Copiar estado/erro **A** | Nada de Cancelar/Forçar encerramento sem suporte. Abrir menu não reconhece nem dispensa aviso. |
| R05 · informações de gravação / diretório | Copiar caminho **E**; Copiar duração/tamanho **A**; Abrir pasta de gravação **N** com comando validado | `items.reveal` abre pasta de anexos do item, não pasta dos áudios originais. Nunca fingir que são a mesma pasta. |

### Pessoas, identificação e voz

| ID / alvo | Ações sugeridas | Condições e limites |
| --- | --- | --- |
| P01 · pessoa da lista, detalhe ou resultado | Abrir perfil **E**; Copiar nome **A**; Copiar e-mail/alias **A** quando realmente disponível; Abrir reuniões recentes **E** | Renomear, mesclar e excluir pessoa são **N**. Foto recebida do diretório não tem edição local garantida. Não oferecer exportação do perfil biométrico. |
| P02 · convidado, organizador, chip/combobox de pessoa | Copiar nome/e-mail **A**; Abrir pessoa local correspondente **A** se vínculo inequívoco; Copiar todos os convidados para clipboard **A**; Usar convidados como candidatos **E** | Só convidado do Outlook não é automaticamente pessoa cadastrada. Combobox em edição mantém menu nativo. Importar pessoa abre fluxo existente com origem/consentimento, não grava de imediato. Usar convidados como candidatos altera o contexto da gravação; não é uma operação de clipboard. |
| P03 · voz/locutor candidato | Ouvir trecho **E**; Identificar/Alterar e lembrar a voz… **E** pelo fluxo atual; Não é participante **E**; Desfazer atribuição **E**; Abrir comparação **A**; Selecionar trechos para lembrar **E** | library_confirm_speaker sempre enfileira memória da voz; não há identificação neutra com enroll=false. Confirmar convidado/novo nome pode criar pessoa. Menu apenas abre SpeakerCard/fluxo equivalente com origem/motivo e explicação; nunca chama confirmação direta ao escolher um nome. Não afirmar que desfazer atribuição apaga voz já aprendida: verificar curation antes dessa promessa. |
| P04 · amostra de voz | Ouvir/Parar **E**; Abrir reunião de origem **A**; Copiar metadados não biométricos **A**; Revogar amostra… **E** | Revogada/inválida não oferece revogação redundante ou reprodução indisponível. Motivo e confirmação existentes mantidos. Reativar amostra revogada não tem comando atual: **N**. |
| P05 · memória de voz da pessoa / falha de aprendizado | Esquecer voz… **E**; Voltar a lembrar **E**; Tentar aprendizado novamente **E** quando falhou; Ver detalhes **A** | Esquecer exige motivo e fluxo atual. Relembrar habilita política futura; não significa restaurar todas as amostras revogadas. Menu principal da pessoa aponta para essa seção antes de ações irreversíveis. |
| P06 · painel técnico de comparação/perfis/espaço | Atualizar **E**; Copiar ID do espaço, versão, hash e metadados mostrados **A**; Abrir pessoa/amostra **A** | Não copiar vetores biométricos como ação padrão. Metadados técnicos só onde úteis; não espalhá-los na lista comum. |

### Arquivos e vínculos

| ID / alvo | Ações sugeridas | Condições e limites |
| --- | --- | --- |
| F01 · arquivo anexado a atividade ou reunião | Abrir **E**; Mostrar pasta de anexos **E**; Copiar nome **A**; Copiar caminho **A**; Mover cópia do anexo para a lixeira… **E** | `items.reveal` revela pasta do item, não seleciona arquivo individual. Mover para a lixeira passa pela confirmação existente e não é “Desvincular referência”. O backend atual move a cópia gerenciada para `.coxinha/trash/<data>/`, não a apaga definitivamente. Sem renomear/mover arquivo até existir comando. |
| F02 · referência a arquivo/pasta/URL | Abrir destino **E**; Copiar endereço/caminho **A**; Remover referência **E** | Remover referência não apaga destino. Se destino ausente, copiar e remover continuam; abrir fica indisponível/explica ausência. “Localizar novamente” é **N**. |
| F03 · fundo da seção de anexos | Incluir arquivos… **E**; Adicionar referência… **E**; Abrir pasta do item **E** se já criada | Evento sem sessão pede preparar notas/sessão antes. Não abrir seletor externo ao simples clique secundário. Arraste/Colar arquivo são **N** até contrato implementado. |
| F04 · vínculo reunião ↔ atividade/nota | Abrir outro item **E**; Copiar título **A**; Remover vínculo **E**; Vincular outro item… **E** na seção | Remover vínculo não apaga nenhum dos dois. Em bloco de preparação, reutilizar a mesma identidade de item. |

### Configurações, formulários e recuperação

| ID / alvo | Ações sugeridas | Condições e limites |
| --- | --- | --- |
| S01 · linha de configuração / título da seção | Copiar nome e valor exibido **A**; Restaurar padrão **A** apenas quando há padrão inequívoco; Abrir página/seção **E** | No controle em si, preservar interação nativa. Reset usa o mesmo caminho de save e recusa de conflito dos botões. Copiar valor não inclui token ou segredo. |
| S02 · atalho configurável / captura de combinação | Alterar… **E**; Restaurar padrão **E**; Copiar combinação **A**; Ver todos os atalhos **E** | Durante captura, Shift+F10/Menu não vira combinação salva por acidente. Conflito mantém valor anterior. Restaurar pode falhar e deve mostrar o erro existente. |
| S03 · dispositivo/modelo/fuso/opção de lista | Copiar nome/valor **A**; Atualizar dispositivos **E** quando aplicável; Restaurar padrão **A** se suportado; fuso extra → Subir/Descer/Remover **E** | Não instalar modelo nem selecionar dispositivo só por botão direito. Opções abertas de Select/Radix não têm menu de domínio sobreposto. Remover fuso não muda reunião. |
| S04 · caminho de vault / armazenamento / diagnóstico | Copiar caminho/diagnóstico **A**; Mostrar diagnóstico **E**; Reindexar… **E** pelo fluxo normal; Abrir pasta do vault **N** | Trocar vault exige seu fluxo de salvamento. Copiar diagnóstico usa o texto mostrado, sem incluir credenciais, conteúdo de nota ou dumps extras. Sem “limpar todos os dados” no contexto. |
| S05 · formulário/sheet/modal | Campos → edição nativa; seletores de arquivo/pasta → N03; texto estático → copiar seleção; botão/checkbox/radio/select → sem menu novo | Cancelar e confirmar continuam explícitos. Click secundário não envia, não aceita consentimento, não fecha dialog. Só objetos de domínio dentro do modal herdam menu correspondente. |
| S06 · falha de tela, recuperação desktop e alerta | Copiar mensagem/caminho/build/sessão **A**; Tentar novamente **E**; Abrir outra seção **E** quando disponível | Descartar e Sair nunca é atalho contextual oculto; manter diálogo de emergência e salvamento. Estado vazio oferece a CTA visível; loading e separador não têm menu. |
| N01 · bandeja nativa | Manter Abrir, Nova nota, Configurações, Sair **E**; possível Pausar/Retomar/Parar captura **N** em implementação separada | Menu da bandeja roda no backend; controle de gravação exige estado e paridade com frontend, não emitido por suposição. Windows/macOS/Linux mantêm apresentação nativa. |
| N02 · notificação do sistema | Preservar somente menu/controles do sistema | call_detector.rs e auto_record.rs não registram clique nem ações na notificação. Abrir reunião/app a partir dela é **N**. Não prometer ações de desktop presentes apenas na faixa do frontend. |
| N03 · seletor nativo de arquivos/pastas e diálogos do sistema | Preservar menus e atalhos do próprio seletor; app só recebe resultado da escolha | Não interceptar contexto de arquivos no diálogo nem copiar dados antes de confirmação. Cancelar não muda vault nem importa áudio. |
| N04 · menu padrão do WebView / fundo sem alvo | Suprimir seletivamente o menu genérico do WebView **A**; preservar edição, seleção e mídia nativas **E** | WebView2 vem com default_context_menus=true no wry instalado; WebKitGTK mantém seu menu. Não oferecer Recarregar/Voltar/Inspecionar como ações do produto em superfícies vazias. Decisão no resolvedor raiz, com prioridade para campos, seleção, mídia e UI de biblioteca ativa. Conferir mouse real em ambos os motores. |
| W13 · nota colorida / Tiptap / fonte bruta preservada | Editar texto/checklist/formatação suportada **E**; Copiar fonte rawBlock/rawInline **A**; ações de nota e Criar atividade **A** mediante integração própria | Este ramo não monta reticências nem overlay ChecklistActions; link está desativado. Imagem/tabela/link não suportados são texto bruto, sem Abrir link/editar imagem ou tabela. Cor usa markup próprio já preservado, diferente do serializer BlockNote. Não assumir paridade com E02–E08. |
| Z00 · composição, provider, hook, container ou decoração | Nenhum menu próprio | Repassar para o filho específico. Inclui separador, badge informativo, progressbar, avatar sem ação, skeleton, controller sem DOM e moldura visual. Não interceptar a cópia de texto existente. |

## 4. Todas as linhas de configurações

A tabela de `SETTINGS_ROWS` é a fonte de abrangência. “Restaurar” abaixo é proposta, não um comando que já existe em todas as linhas. Nunca restaurar grupos inteiros por efeito colateral.

| Página / linha | Botão direito proposto |
| --- | --- |
| Aparência / tema | Copiar valor; Restaurar Sistema; escolher tema pelos controles existentes |
| Aparência / destaque | Copiar nome/hex efetivo; Restaurar Tangerina |
| Aparência / ambiente visual | Copiar Ligado/Desligado; Restaurar padrão declarado |
| Aparência / tamanho da fonte | Copiar valor; Restaurar 16; manter slider/teclado normal |
| Aparência / contraste | Copiar valor; Restaurar 100% |
| Aparência / fonte de interface | Campo nativo; Copiar família; Restaurar sistema limpa só esse campo |
| Aparência / fonte mono | Campo nativo; Copiar família; Restaurar sistema limpa só esse campo |
| Aparência / idioma | Copiar valor resolvido e preferência; Restaurar Automático |
| Atalhos / nova nota | Alterar; Restaurar padrão; Copiar combinação |
| Atalhos / abrir app | Alterar; Restaurar padrão; Copiar combinação |
| Atalhos / agenda | Alterar; Restaurar padrão; Copiar combinação |
| Atalhos / reuniões | Alterar; Restaurar padrão; Copiar combinação |
| Atalhos / alternar gravação | Alterar; Restaurar padrão; Copiar combinação |
| Atalhos / todos | Abrir lista; Copiar combinação da linha, sem alteração em atalho não configurável |
| Gravação / microfone | Copiar nome; Atualizar dispositivos; Usar padrão do sistema quando permitido |
| Gravação / saída | Copiar nome; Atualizar dispositivos; Usar padrão do sistema quando permitido |
| Gravação / detecção | Abrir configuração; Copiar estado; manter toggle explícito |
| Gravação / gravar automaticamente | Copiar estado; manter toggle explícito e a regra de habilitar detecção |
| Gravação / parar com a chamada | Copiar estado; manter toggle explícito, sem afetar captura em andamento por mero menu |
| Transcrição / ao vivo | Copiar estado; abrir controles existentes; distinguir de captura |
| Transcrição / backlog | Copiar valor; Restaurar padrão declarado pelo backend |
| Transcrição / modelo ao vivo | Copiar nome/estado; Abrir configuração; Baixar pelo botão existente, sem disparo implícito |
| Transcrição / threads | Copiar valor; Restaurar padrão validado |
| Transcrição / transcritor | Copiar engine; seleção normal; sem “baixar modelo” se não houver fluxo nessa opção |
| Transcrição / diarizador | Copiar engine; seleção normal; respeitar disponibilidade |
| Calendário / fuso local | Copiar identificador e offset; Restaurar fuso do sistema |
| Calendário / fusos extras | Por item: Copiar, Subir, Descer, Remover; sem alterar eventos |
| Calendário / fotos do diretório | Copiar estado; Abrir permissão/autorizar pelo fluxo atual; não pedir consentimento ao abrir menu |
| Integrações / Outlook | Sincronizar; Abrir configuração; Reconectar se necessário; Desconectar pelo fluxo explícito |
| Títulos e resumos / destino | Campo/Select normal; Copiar destino; Restaurar só se houver padrão declarado |
| Títulos e resumos / porta | Campo nativo; Copiar; Restaurar porta padrão pelo mesmo validador |
| Títulos e resumos / modelo | Campo nativo; Copiar nome; não inventar catálogo remoto |
| Títulos e resumos / teste | Copiar resultado; Testar pelo comando existente, consciente do endpoint configurado |
| Títulos e resumos / sugerir títulos | Copiar estado; abrir configuração; toggle explícito |
| Títulos e resumos / resumos | Copiar estado; abrir configuração; toggle explícito |
| Armazenamento / vault | Copiar caminho; Abrir pasta requer novo comando; trocar pelo formulário atual |
| Armazenamento / reindexar | Abrir ação normal; Copiar resultado; sem reset ou exclusão de arquivos |
| Diagnósticos / diagnóstico | Mostrar; Copiar texto exibido; Copiar caminho do log |

## 5. O que não deve aparecer como recurso pronto

| Função sugerível no futuro | Dependência que falta hoje |
| --- | --- |
| Nova aba/nova janela, link externo para reunião/pessoa/bloco/instante | Contrato de roteamento e, quando externo, registro/recepção de deep link. Histórico em memória não resolve isso. |
| Seleção múltipla de itens e ações em lote no quadro | Estado de seleção de domínio, regras de ações mistas, undo composto e acessibilidade. React Flow sozinho não fornece essa semântica. |
| Copiar/colar ou duplicar área/atividade com conteúdo | Serialização de itens, clonagem das notas, reposicionamento, referências, anexos e dependências internas/externas. |
| Exportar TXT/SRT/VTT, áudio ou clipe | Formato, seleção de destino, permissões e comandos de exportação; URLs temporárias de playback não servem. |
| Excluir reunião, gravação, pessoa; arquivar; mesclar pessoa | Comandos, efeito sobre notas/áudio/identificação/vínculos e estratégia de recuperação. Não existe API equivalente exposta hoje. |
| Renomear/mover anexo; relocalizar referência quebrada | Operação validada no backend e atualização de referências. |
| Ignorar aplicativo para sempre | Preferência persistente, filtro de processo e distinção entre episódio e aplicativo. |
| Cancelar job de transcrição/geração | Cancelamento no executor e tratamento dos resultados parciais. |
| Alterar dados remotos de convite por atalhos locais | Permissão Graph, semântica de ocorrência/série e revisão explícita antes de envio. |

Essas lacunas estão mapeadas; não são pendências escondidas do levantamento. A recomendação é começar pelos comandos existentes e pelas adaptações simples identificadas como A.

## 6. Desenho de implementação recomendado

O inventário de 259 componentes é uma trilha de auditoria, não a arquitetura de execução. Na implementação, usar cerca de 15 tipos de alvo (nota, cartão, área, aresta, canvas, reunião/evento, trecho, locutor, pessoa, amostra, anexo, referência, vínculo, configuração e aviso), marcados no DOM com tipo e ID. Um registro de comandos compartilhado recebe um contexto tipado: tipo e ID do objeto, origem da tela, estado atual, seleção textual e ponto do canvas quando relevante. Ele calcula label, atalho, visibilidade, disponibilidade, confirmação e execução. Comandos ligados à seleção (`taskToActivity`, `linkedTask`, remoção via atalho) precisam receber IDs explícitos antes de entrarem nesse registro. `patch`, `layer`, `removeFromBoard`, `demote`, `forgetNote` e `disconnect` já recebem ID; o resolvedor deve manter separados itemId/noteId. Os mesmos comandos alimentam reticências, botão direito e atalhos; a política de gravação continua no backend. Não montar listas de ações duplicadas em cada tela.

Um componente comum de menu cuida de portal, colisão na janela, teclado, submenus, restauração de foco e camada modal. Reutilizar o sistema de camadas/atalhos existente; o projeto tem Radix Dialog/Select, mas ainda não tem `@radix-ui/react-context-menu`. Recomendo `@radix-ui/react-context-menu` para manter a mesma família de Dialog/Select, validando a integração modal e Escape; um portal independente não é alternativa equivalente. Tratar o evento `contextmenu` como entrada comum, com posicionamento pelo alvo para invocação por teclado. Controles não focáveis mantêm alternativa visível. Não cadastrar cegamente novos atalhos duplicados. Não substituir de saída todos os dropdowns existentes: compartilhar comandos primeiro.

Prioridade recomendada, toda dentro do mapa atual:

1. N04, fundamentos de alvo/foco/camadas, guardas de mouse e comandos por ID; W01–W05, F01/F02/F04, M01/M02 e T01 com funções existentes/adaptações explícitas.
2. Reunião única reutilizada em Hoje, calendário, revisão e busca; trecho de transcrição, resumo e gravação.
3. Pessoas/voz com a explicação de aprendizado na confirmação; configurações começam por copiar valor. Resets por linha só com padrão e save validados, sem criar 38 caminhos novos por obrigação. Bibliotecas conservam seus menus; meeting fixture não entra em entrega funcional.
4. Capacidades N entram só depois de definir seus contratos. Não colocar itens sem função ou eternamente desabilitados para parecer cobertura.

## 7. Critérios de aceite para a implementação

| Grupo | Verificação necessária |
| --- | --- |
| Alvo e propagação | Clicar B com A selecionado; aresta sobre canvas; arquivo dentro de reunião; pessoa dentro de transcrição; nota na prévia da Hoje; campos dentro de cards. Só o alvo correto recebe ação. |
| Nenhum efeito na abertura | Abrir/fechar não muda cursor/seleção, nota, progresso, calendário, playback, captura, contador de auto-stop ou resposta remota. |
| Texto/editor | Seleção parcial e múltiplos blocos; clipboard com permissão negada; IME; ortografia nativa; Ctrl/Cmd+C/V/Z; nota com buffer não salvo; editores normal e colorido. |
| Teclado/camadas | Menu dentro de sheet não fecha o sheet nem perde foco; alvo não focável tem alternativa visível; Ctrl+clique macOS não cria/arrasta. Shift+F10/Menu, setas, Home/End, Enter, Escape, submenu, foco de volta; paleta aberta, modal aberto, formulário de consentimento e captura de atalho. |
| Geometria/gesto | Quatro cantos, scroll, font-size 12/16/20, zoom do canvas 10–200%, resize, pan, drag de nota e alças de conexão. Criação usa coordenada lógica correta. |
| Estado concorrente | Alvo removido, arquivo ausente, backend falhando, gravação muda enquanto menu está aberto, job termina, mudança de versão de transcrição, conta desconecta. Revalidar no execute. |
| Dados/recuperação | Lixeira com desfazer; remover do quadro preserva nota e undo restaura as arestas do itemId exato; remover área preserva filhos; remover referência preserva arquivo; revogar mantém motivo; erro de save não perde buffer. |
| Envio/gravação | Responder sempre passa pela revisão; consentimento nunca implícito; gravação sem segunda captura acidental; Quit com `exit_complete`; fechar janela continua bandeja. |
| Plataformas | Menu padrão Recarregar/Voltar suprimido seletivamente em fundo sem alvo, edição/seleção/mídia preservadas. Mouse real no WebKitGTK/Linux e WebView2/Windows; menu nativo de mídia/edição; Ctrl-clique/macOS quando suportado. Não declarar equivalência apenas com teste sintético DOM. |
| Cobertura | Testes por comando e por regra de alvo/estado; smoke dos alvos principais. Não criar 259 testes que só repetem a mesma primitiva. |

## 8. Inventário completo de componentes

Cada componente nomeado conserva uma decisão explícita. IDs remetem ao catálogo; composição sem menu próprio é uma decisão, não política universal para suprimir o menu nativo. A supressão do WebView é N04.

### src

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [App](../../src/App.tsx#L8) | Z00 | Providers de query/router e lifecycle; nenhum menu de aplicação global. |
| [(módulo / render anônimo / controlador)](../../src/main.tsx#L1) | Z00 | Entrada/boot da interface; sem alvo de botão direito. |
| [(módulo / render anônimo / controlador)](../../src/router.tsx#L1) | Z00 | Registro de rotas, loaders e redirects; sem menu próprio. |

### src/components/AppShell

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [SearchBar](../../src/components/AppShell/SearchBar.tsx#L9) | G03 | Botão global abre a paleta; não simular menu de edição onde ainda não é input. |
| [WindowChromeProvider](../../src/components/AppShell/WindowChrome.tsx#L10) | Z00 | Provider de estado nativo; não renderiza alvo próprio. Guardas primárias recusam Ctrl+clique macOS para não iniciar drag/resize secundário. |
| [WindowDragRegion](../../src/components/AppShell/WindowChrome.tsx#L15) | G01 | Região vazia da barra: ações de janela, sem iniciar drag secundário. Guardas primárias recusam Ctrl+clique macOS para não iniciar drag/resize secundário. |
| [WindowChrome](../../src/components/AppShell/WindowChrome.tsx#L38) | G01 | Somente regiões vazias e marca; os botões de janela mantêm ação primária. Guardas primárias recusam Ctrl+clique macOS para não iniciar drag/resize secundário. |
| [WindowFrame](../../src/components/AppShell/WindowFrame.tsx#L86) | Z00 | Bordas/cantos de resize não abrem menu; filhos resolvem seu próprio alvo. Guardas primárias recusam Ctrl+clique macOS para não iniciar drag/resize secundário. |

### src/components/Shell

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [NavRail](../../src/components/Shell/NavRail.tsx#L45) | G02, R01, G03 | Seções abrem navegação; pesquisa abre paleta; controle de captura herda gravação. |
| [ShellFrame](../../src/components/Shell/Shell.tsx#L30) | Z00 | Composição e link de pular conteúdo; não interceptar menu dos filhos. |
| [Shell](../../src/components/Shell/Shell.tsx#L68) | Z00 | Composição e link de pular conteúdo; não interceptar menu dos filhos. |

### src/components/ui

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [Button](../../src/components/ui/Button.tsx#L15) | Z00 | Sem menu genérico de botão; só recebe menu do objeto se um chamador definir contexto explícito. |
| [ButtonLink](../../src/components/ui/ButtonLink.tsx#L16) | W11 | Link conserva Abrir/Copiar endereço quando destino é real; navegação interna segue destino do app. |
| [Card](../../src/components/ui/Card.tsx#L6) | Z00 | Moldura não sabe identidade do objeto; menu pertence ao conteúdo, não a todo Card. |
| [CardHeader](../../src/components/ui/Card.tsx#L23) | Z00 | Moldura não sabe identidade do objeto; menu pertence ao conteúdo, não a todo Card. |
| [CardBody](../../src/components/ui/Card.tsx#L38) | Z00 | Moldura não sabe identidade do objeto; menu pertence ao conteúdo, não a todo Card. |
| [CardFooter](../../src/components/ui/Card.tsx#L48) | Z00 | Moldura não sabe identidade do objeto; menu pertence ao conteúdo, não a todo Card. |
| [PageHeader](../../src/components/ui/Card.tsx#L60) | Z00 | Moldura não sabe identidade do objeto; menu pertence ao conteúdo, não a todo Card. |
| [Alert](../../src/components/ui/Feedback.tsx#L16) | S06, Z00 | Alerta: copiar texto/ação de recuperação; badge/estado vazio sem menu próprio. |
| [EmptyState](../../src/components/ui/Feedback.tsx#L38) | Z00 | CTA explícita e texto copiável; sem menu próprio. |
| [Badge](../../src/components/ui/Feedback.tsx#L55) | Z00 | Informação decorativa; herda objeto pai se houver contexto. |
| [Field](../../src/components/ui/Field.tsx#L28) | Z00 | Rótulo e provider de campo; controle filho mantém edição nativa. |
| [Input](../../src/components/ui/Input.tsx#L10) | E01 | Manter menu nativo de edição, seleção, clipboard, undo e ortografia suportada. |
| [Textarea](../../src/components/ui/Input.tsx#L19) | E01 | Manter menu nativo de edição, seleção, clipboard, undo e ortografia suportada. |
| [OptionItem](../../src/components/ui/Select.tsx#L53) | Z00, L09 | Opção Radix usa lista normal; sem menu contextual sobreposto. |
| [Select](../../src/components/ui/Select.tsx#L69) | S03, Z00, L09 | Trigger/opção não abre outro menu sobre a lista Radix; ações da configuração ficam na linha. |
| [Sheet](../../src/components/ui/Sheet.tsx#L23) | S05, L09 | Preservar camada modal, foco e campos; só objetos contidos recebem menu de domínio. ContextMenu integra DismissableLayer ou portal dentro de Dialog.Content; portal isolado em body pode ficar bloqueado. |

### src/features/agenda

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [CategoryLabel](../../src/features/agenda/CategoryLabel.tsx#L6) | M05 | Chip copia nome; alteração remota pertence ao evento; não confundir com filtro. |
| [EventCategories](../../src/features/agenda/EventCategories.tsx#L23) | M05 | Reusar seletor de categorias do evento e estados de permissão/reconexão. |
| [OutlookConnectionCard](../../src/features/agenda/OutlookConnectionCard.tsx#L24) | M09 | Sincronizar/abrir configuração/reconectar; desconectar pelo fluxo explícito. |

### src/features/board

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [BoardCanvas](../../src/features/board/BoardCanvas.tsx#L47) | W01, W02, W03, W04, W05, W09, L08, N04 | Resolver painel/nó/aresta/minimapa; reservar botão direito para menu, sem pan secundário implícito. Supressão seletiva do menu WebView e semântica de itemId explícito; undo de remoção restaura arestas. |
| [BoardCardResizer](../../src/features/board/BoardCardResizer.tsx#L5) | Z00 | Alças de tamanho não têm menu de objeto nem iniciam resize secundário. |
| [NumberField](../../src/features/board/BoardFields.tsx#L7) | E01 | Campo numérico mantém clipboard/seleção nativos; sem menu de geometria. |
| [AreaFields](../../src/features/board/BoardFields.tsx#L50) | W04, E01 | Cor/nome da área e propriedade com edição nativa. |
| [LayoutFields](../../src/features/board/BoardFields.tsx#L89) | W04, W08, E01 | Propriedades no cabeçalho; números/nomes conservam edição e cor usa seletor normal. |
| [CardNode](../../src/features/board/BoardNodes.tsx#L43) | W02, W03 | Atividade e nota têm ações distintas pelo kind; checklist do card é prévia. |
| [AreaNode](../../src/features/board/BoardNodes.tsx#L143) | W04 | Renomear/cor/focar/organizar/remover área mantendo filhos. |
| [AreaName](../../src/features/board/BoardNodes.tsx#L211) | E01 | Input de renomear mantém edição nativa; contexto não salva/cancela implicitamente. |
| [DependencyEdge](../../src/features/board/BoardNodes.tsx#L243) | W05 | Abrir endpoints/remover a conexão específica, sem atingir canvas. |
| [BoardZoom](../../src/features/board/BoardZoom.tsx#L8) | W09 | Ajustar todos/100%/focar seleção pelo mesmo conjunto de comandos de visão. |

### src/features/board/editor

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [CanvasNote](../../src/features/board/editor/CanvasNote.tsx#L24) | W13, E01 | Tiptap colorido: edição suportada e fonte bruta; sem reticências/overlay/link/tabela/imagem de domínio prontos. |
| [CanvasNoteContent](../../src/features/board/editor/CanvasNote.tsx#L48) | W13, E01 | Tiptap colorido: edição suportada e fonte bruta; sem reticências/overlay/link/tabela/imagem de domínio prontos. |
| [CanvasNoteBody](../../src/features/board/editor/CanvasNote.tsx#L68) | W13, E01 | Tiptap colorido: edição suportada e fonte bruta; sem reticências/overlay/link/tabela/imagem de domínio prontos. |
| [CanvasTextEditor](../../src/features/board/editor/CanvasTextEditor.tsx#L9) | W13, E01 | Tiptap colorido: edição suportada e fonte bruta; sem reticências/overlay/link/tabela/imagem de domínio prontos. |
| [CanvasTextView](../../src/features/board/editor/CanvasTextView.tsx#L4) | W13, E01 | Tiptap colorido: edição suportada e fonte bruta; sem reticências/overlay/link/tabela/imagem de domínio prontos. |

### src/features/capture

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [BackgroundLine](../../src/features/capture/BackgroundWork.tsx#L29) | R04 | Job em segundo plano oferece abrir estado; não cancelar sem suporte. |
| [RecordButton](../../src/features/capture/BackgroundWork.tsx#L42) | R01 | Comandos explícitos de captura pelo serviço compartilhado. |
| [EndedWithCall](../../src/features/capture/BackgroundWork.tsx#L61) | R04 | Abrir reunião e dispensar aviso; abertura de menu não dispensa. |
| [(módulo / render anônimo / controlador)](../../src/features/capture/CaptureController.tsx#L1) | Z00 | Controlador sem DOM, proprietário dos eventos; nenhum menu. |
| [LiveBadge](../../src/features/capture/LiveBadge.tsx#L12) | R01 | Badge pode abrir controles da captura correspondente; não confundir playback/transcrição. |
| [RecorderStrip](../../src/features/capture/RecorderStrip.tsx#L54) | R01, R02, R03, R04, G01, G03 | Resolver subalvo da barra: captura, aviso, marca, pesquisa ou janela. |
| [Levels](../../src/features/capture/recorderParts.tsx#L45) | Z00 | Medidores informativos, sem menu próprio. |
| [DetectedCall](../../src/features/capture/recorderParts.tsx#L58) | R02 | Gravar/ver detalhes/ignorar apenas episódio atual. |
| [AutoStopNotice](../../src/features/capture/recorderParts.tsx#L119) | R03 | Parar ou continuar, sem reiniciar relógio ao abrir menu. |
| [LiveToggle](../../src/features/capture/recorderParts.tsx#L158) | T06 | Transcrição ao vivo usa pause de live, nunca pause da captura. |

### src/features/detection

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [AutoRecordSettings](../../src/features/detection/AutoRecordSettings.tsx#L9) | S01 | Linha de preferência mantém save atômico e regra de habilitar detecção; toggle explícito. |
| [(módulo / render anônimo / controlador)](../../src/features/detection/CallDetectionController.tsx#L1) | Z00 | Controlador sem DOM; nenhum menu e nenhuma alteração de política por abertura. |
| [DetectionSettings](../../src/features/detection/DetectionSettings.tsx#L8) | S01 | Copiar estado/abrir configuração; preservar unsupported/failed e toggle atual. |
| [MeetingDetails](../../src/features/detection/MeetingDetails.tsx#L16) | R02, P02, M02 | Detalhes da chamada herdam convite/convidado; título em input usa edição nativa. |
| [RecordTarget](../../src/features/detection/RecordTarget.tsx#L11) | R02, M01 | Menu do alvo usa ID do evento/solo; selecionar não deve iniciar captura inadvertidamente. |

### src/features/hoje

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [AgendaPanel](../../src/features/hoje/AgendaPanel.tsx#L26) | H01 | Cada reunião usa M01/M02; painel/grupo sem objeto único só navega ou copia texto. |
| [AgendaGroup](../../src/features/hoje/AgendaPanel.tsx#L81) | Z00, H01 | Grupo não tem reunião única; delega itens e permite texto selecionável. |
| [AgendaItem](../../src/features/hoje/AgendaPanel.tsx#L94) | H01 | Cada reunião usa M01/M02; painel/grupo sem objeto único só navega ou copia texto. |
| [HojeRoute](../../src/features/hoje/HojeRoute.tsx#L36) | Z00 | Saudação, composição e resumo textual sem menu de domínio. |
| [Lede](../../src/features/hoje/HojeRoute.tsx#L102) | Z00 | Saudação/data/resumo, sem menu de domínio. |
| [Panel](../../src/features/hoje/Panel.tsx#L17) | Z00, S06 | Moldura sem menu; erro e estado vazio mantêm CTA/retry e texto copiável. |
| [PanelError](../../src/features/hoje/Panel.tsx#L41) | S06 | Copiar erro e retry atual; sem reload global. |
| [PanelEmpty](../../src/features/hoje/Panel.tsx#L53) | Z00 | CTA explícita, sem objeto inventado. |
| [PanelLoading](../../src/features/hoje/Panel.tsx#L62) | Z00 | Skeleton sem menu. |
| [ReviewPanel](../../src/features/hoje/SidePanels.tsx#L16) | H01 | Grupo abre revisão; itens resolvem reunião individual. |
| [ReviewItem](../../src/features/hoje/SidePanels.tsx#L37) | H01 | Abrir primeira/revisar grupo; não aplicar ação de reunião a todos sem seleção. |
| [NotesPanel](../../src/features/hoje/SidePanels.tsx#L74) | W03 | Menu em cada nota recente, não no painel inteiro. |
| [WorkspacePreview](../../src/features/hoje/WorkspacePreview.tsx#L25) | H02 | Distinguir área, cartão/nota e fundo da prévia. |
| [WeekPanel](../../src/features/hoje/WorkspacePreview.tsx#L110) | H03 | Dia/período: ver reuniões e copiar resumo. |

### src/features/items

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [ItemFiles](../../src/features/items/ItemFiles.tsx#L21) | F01, F02, F03 | Separar cópia gerenciada e referência externa; deletar cópia exige confirmação existente. |
| [FileRow](../../src/features/items/ItemFiles.tsx#L194) | F01 | Arquivo gerenciado: abrir/pasta/copiar/mover cópia para a lixeira com confirmação. |
| [ReferenceRow](../../src/features/items/ItemFiles.tsx#L249) | F02 | Referência: abrir/copiar/remover vínculo, sem apagar destino. |
| [ItemLinks](../../src/features/items/ItemLinks.tsx#L47) | F04 | Abrir/desvincular outro objeto; fundo permite escolher vínculo sem apagar objetos. |
| [MeetingFiles](../../src/features/items/MeetingFiles.tsx#L8) | F03 | Reunião/evento sem sessão passa por preparação antes de gerenciar pasta. |

### src/features/live

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [LiveSettings](../../src/features/live/LiveSettings.tsx#L18) | S01, S03 | Configuração/modelo/download pelo fluxo existente; copiar valor sem disparar instalação. |
| [LiveTranscriptPanel](../../src/features/live/LiveTranscriptPanel.tsx#L13) | T06 | Copiar texto atual, pausar/retomar transcrição e abrir reunião; sem pausar captura implicitamente. |
| [TitleLlmSettings](../../src/features/live/TitleLlmSettings.tsx#L9) | S01, S05 | Inputs nativos; copiar configuração não secreta/resultado; testar só como ação escolhida. |
| [TitleSuggestionNote](../../src/features/live/TitleSuggestionNote.tsx#L11) | T04 | Copiar título/origem e desfazer sugestão via comando atual. |

### src/features/meetings

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [JointPlaybackControls](../../src/features/meetings/JointPlaybackControls.tsx#L7) | T05 | Comandos do player conjunto preservam sincronização e posição de todas as faixas. |
| [(módulo / render anônimo / controlador)](../../src/features/meetings/MeetingBlock.tsx#L1) | Z00 | Demonstração com fixtures e sem round-trip persistente; fora do menu funcional de reunião até contrato real. |
| [MeetingCard](../../src/features/meetings/MeetingCard.tsx#L14) | Z00 | Demonstração com fixtures e sem round-trip persistente; fora do menu funcional de reunião até contrato real. |
| [MeetingCardInner](../../src/features/meetings/MeetingCard.tsx#L38) | Z00 | Demonstração com fixtures e sem round-trip persistente; fora do menu funcional de reunião até contrato real. |
| [TabButton](../../src/features/meetings/MeetingCard.tsx#L94) | Z00 | Demonstração com fixtures e sem round-trip persistente; fora do menu funcional de reunião até contrato real. |
| [TabPanel](../../src/features/meetings/MeetingCard.tsx#L121) | Z00 | Demonstração com fixtures e sem round-trip persistente; fora do menu funcional de reunião até contrato real. |
| [ParticipantContextForMeeting](../../src/features/meetings/ParticipantContext.tsx#L6) | P02, S05 | Linha: copiar nome/e-mail; editar/remover candidato passa pelo formulário e save atuais. |
| [ParticipantContext](../../src/features/meetings/ParticipantContext.tsx#L139) | P02, S05 | Linha: copiar nome/e-mail; editar/remover candidato passa pelo formulário e save atuais. |
| [PeopleDirectory](../../src/features/meetings/PeopleDirectory.tsx#L16) | P01 | Composição do diretório; menu apenas na pessoa/voz concreta. |
| [PersonCombobox](../../src/features/meetings/PersonCombobox.tsx#L14) | P02, E01 | Campo editável nativo; opções não ganham menu aninhado; identificação mantém confirmação. |
| [OptionMeta](../../src/features/meetings/PersonCombobox.tsx#L137) | Z00 | Descrição de opção; sem menu próprio. |
| [PersonFormSheet](../../src/features/meetings/PersonFormSheet.tsx#L21) | S05 | Nome/origem com edição nativa; criar exige validação/consentimento atual. |
| [PersonVoiceSamples](../../src/features/meetings/PersonVoiceSamples.tsx#L12) | P04, P06 | Amostra resolve estado e origem; grupos/contagens só copiam metadados. |
| [ProcessingControls](../../src/features/meetings/ProcessingControls.tsx#L52) | T03, S05 | Reprocessar pela configuração validada; JSON em textarea conserva menu nativo. |
| [ProcessingPanelForMeeting](../../src/features/meetings/ProcessingPanel.tsx#L13) | T03, P03, P06 | Separar transcrição, revisão de pessoa e detalhes técnicos; sem cancelamento inexistente. |
| [ProcessingPanel](../../src/features/meetings/ProcessingPanel.tsx#L167) | T03, P03, P06 | Separar transcrição, revisão de pessoa e detalhes técnicos; sem cancelamento inexistente. |
| [RecordingDetail](../../src/features/meetings/RecordingDetail.tsx#L16) | T05, R05, T03 | Players usam política de mídia; informações e transcrição recebem alvos específicos. |
| [RecordingInformation](../../src/features/meetings/RecordingInformation.tsx#L12) | R05 | Copiar diretório/duração/tamanho; abrir pasta de gravação exige comando próprio. |
| [SelectedVoiceEnrollment](../../src/features/meetings/SelectedVoiceEnrollment.tsx#L10) | P03 | Ouvir/selecionar/lembrar trechos elegíveis com origem e consentimento; sem aprendizado implícito. Confirmar identificação pode criar pessoa e sempre enfileira memória da voz; o menu abre o fluxo com origem/motivo e explica esse efeito. |
| [SpeakerCard](../../src/features/meetings/SpeakerCard.tsx#L29) | P03 | Ouvir, identificar/alterar, rejeitar participante e revogar atribuição preservando motivo. Confirmar identificação pode criar pessoa e sempre enfileira memória da voz; o menu abre o fluxo com origem/motivo e explica esse efeito. |
| [FoldedSpeakers](../../src/features/meetings/SpeakerGroups.tsx#L9) | P03 | Grupo recolhido só navega/copia; atribuição rejeitada oferece desfazer conforme comando atual. |
| [RejectedSpeakers](../../src/features/meetings/SpeakerGroups.tsx#L25) | P03 | Grupo recolhido só navega/copia; atribuição rejeitada oferece desfazer conforme comando atual. |
| [SpeakerReviewForRun](../../src/features/meetings/SpeakerReview.tsx#L23) | P03, P02 | Voz específica tem menu; importação/criação seguem sheets, não ocorrem ao abrir menu. Confirmar identificação pode criar pessoa e sempre enfileira memória da voz; o menu abre o fluxo com origem/motivo e explica esse efeito. |
| [SpeakerReview](../../src/features/meetings/SpeakerReview.tsx#L315) | P03, P02 | Voz específica tem menu; importação/criação seguem sheets, não ocorrem ao abrir menu. Confirmar identificação pode criar pessoa e sempre enfileira memória da voz; o menu abre o fluxo com origem/motivo e explica esse efeito. |
| [SpeakerVoiceState](../../src/features/meetings/SpeakerVoiceState.tsx#L8) | P05 | Tentar novamente só em aprendizado falho; copiar estado sem mudar política. |
| [TranscriptReader](../../src/features/meetings/TranscriptReader.tsx#L17) | T03, T02 | Documento/versão e grupo de voz; linha recebe T01. |
| [Line](../../src/features/meetings/TranscriptReader.tsx#L184) | T01, E01 | Copiar/ir para tempo/corrigir/ver original do segmento exato; textarea nativa. |
| [VoiceComparisonPanel](../../src/features/meetings/VoiceComparisonPanel.tsx#L8) | P06, P01 | Comparação copia metadados mostrados e abre pessoa; não exportar vetor biométrico. |
| [VoiceProfilesPanel](../../src/features/meetings/VoiceProfilesPanel.tsx#L14) | P06, P01 | Perfil abre pessoa; atualizar/carregar mais continuam controles explícitos. |
| [VoiceSpaceInfo](../../src/features/meetings/VoiceSpaceInfo.tsx#L3) | P06 | Copiar identificador, hash e preprocessamento mostrados; sem menu de edição do espaço. |
| [(módulo / render anônimo / controlador)](../../src/features/meetings/voiceControls.tsx#L1) | Z00 | Constantes de classes e formatação de tempo; não renderiza componente. |

### src/features/meetingsHub

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [CalendarBlock](../../src/features/meetingsHub/CalendarBlock.tsx#L69) | M01, M02 | Mesmo menu da reunião/evento para bloco de hora ou dia inteiro; sem criar reunião sob bloco. |
| [CalendarHome](../../src/features/meetingsHub/CalendarHome.tsx#L50) | Z00, M03 | Composição do calendário; ações por evento/célula, retry no erro. |
| [CalendarMatchBanner](../../src/features/meetingsHub/CalendarMatches.tsx#L34) | M07 | Banner abre revisão; associação só no candidato escolhido. |
| [CalendarGrid](../../src/features/meetingsHub/CalendarPage.tsx#L16) | M03 | Grid delega ao dia/mês e aos eventos; não substituir menus de objeto por menu global. |
| [CalendarRail](../../src/features/meetingsHub/CalendarRail.tsx#L25) | M04, M05 | Mini mês resolve dia; categoria resolve filtro local, não escrita remota. |
| [CategoryFilter](../../src/features/meetingsHub/CalendarRail.tsx#L51) | M05 | Isolar/limpar filtro local e copiar nome; sem escrita de categoria remota. |
| [CalendarToolbar](../../src/features/meetingsHub/CalendarToolbar.tsx#L26) | M03, M04, G03 | Sem menu por botão; barra vazia pode oferecer hoje, nova reunião e fusos; pesquisa abre paleta. |
| [NotesPlaceholder](../../src/features/meetingsHub/DetailPlaceholders.tsx#L6) | Z00 | Preparar pelo botão atual, sem conteúdo para copiar/apagar. |
| [MediaPlaceholder](../../src/features/meetingsHub/DetailPlaceholders.tsx#L39) | S06 | Retry se disponível; sem menu de áudio inexistente. |
| [Disclosure](../../src/features/meetingsHub/Disclosure.tsx#L6) | Z00 | Abrir/recolher pelo controle normal; sem menu recursivo. |
| [EventLinks](../../src/features/meetingsHub/EventDetails.tsx#L20) | M02, W11 | Entrar/Outlook/copiar link validado; não transformar URL temporária em pública. |
| [EventRows](../../src/features/meetingsHub/EventDetails.tsx#L85) | M08, P02 | Local/organizador/resposta com cópia e abertura do fluxo existente. |
| [InvitationRow](../../src/features/meetingsHub/EventDetails.tsx#L116) | M08 | Copiar mensagem do convite exibida/abrir Outlook. |
| [FindingBanner](../../src/features/meetingsHub/FindingBanner.tsx#L55) | R04, T03 | Recuperar/transcrever/revisar no estado correto; não repetir job ocupado. |
| [ImportAudioSheet](../../src/features/meetingsHub/ImportAudioSheet.tsx#L16) | S05 | Escolher arquivo/importar no fluxo atual; campo de título nativo; sem colar caminho ocultamente. |
| [AvatarStack](../../src/features/meetingsHub/InviteeList.tsx#L15) | P02 | Copiar convidado/e-mail/todos; só abrir perfil com associação inequívoca. |
| [InviteesRow](../../src/features/meetingsHub/InviteeList.tsx#L35) | P02 | Copiar convidado/e-mail/todos; só abrir perfil com associação inequívoca. |
| [PersonRow](../../src/features/meetingsHub/InviteeList.tsx#L148) | P02 | Copiar convidado/e-mail/todos; só abrir perfil com associação inequívoca. |
| [MeetingDetail](../../src/features/meetingsHub/MeetingDetail.tsx#L49) | M01, M02, T03, T04 | Menu do objeto no cabeçalho; notas, transcrição, pessoas e anexos prevalecem dentro do conteúdo. |
| [MeetingHeading](../../src/features/meetingsHub/MeetingHeading.tsx#L13) | M08, M01 | Renomear sessão e copiar título; input de edição preserva menu nativo. |
| [MeetingInspector](../../src/features/meetingsHub/MeetingInspector.tsx#L52) | P02, R05, T03 | Participantes, áudio e ações de processamento têm seus contextos; labels comuns copiáveis. |
| [MeetingNotes](../../src/features/meetingsHub/MeetingNotes.tsx#L8) | W10, E01 | Notas embutidas mantêm identidade: sem duplicar/excluir pelo editor de reunião. |
| [MeetingPage](../../src/features/meetingsHub/MeetingPage.tsx#L14) | M01 | Container de detalhe; menu só com objeto carregado, retry quando falha. |
| [MeetingPeek](../../src/features/meetingsHub/MeetingPeek.tsx#L47) | M01, M02 | Composição do mesmo menu de reunião; cada propriedade interna preserva alvo específico. |
| [MeetingRowList](../../src/features/meetingsHub/MeetingRowList.tsx#L22) | M01, M02 | Linha resolve ID exato de evento/sessão/gravação; metadados herdam a linha. |
| [RowButton](../../src/features/meetingsHub/MeetingRowList.tsx#L34) | M01, M02 | Linha resolve ID exato de evento/sessão/gravação; metadados herdam a linha. |
| [RowMeta](../../src/features/meetingsHub/MeetingRowList.tsx#L62) | Z00 | Metadados herdam menu da reunião clicada, sem menu separado. |
| [MeetingsHubRoute](../../src/features/meetingsHub/MeetingsHubRoute.tsx#L46) | Z00 | Orquestra layout e sheets; sem menu global que capture filhos. |
| [MiniMonth](../../src/features/meetingsHub/MiniMonth.tsx#L11) | M04, M03 | Dia oferece abrir/nova reunião na data; setas de mês sem menu próprio. |
| [MonthGrid](../../src/features/meetingsHub/MonthGrid.tsx#L15) | M03 | Célula vazia oferece reunião na data e abrir dia. |
| [MonthItem](../../src/features/meetingsHub/MonthGrid.tsx#L79) | M01, M02 | Mesmo evento/sessão nas visões dia/semana/mês/lista. |
| [NewMeetingSheet](../../src/features/meetingsHub/NewMeetingSheet.tsx#L32) | S05 | Campos nativos e revisão do efeito remoto; clique secundário nunca cria reunião. |
| [NowStrip](../../src/features/meetingsHub/NowStrip.tsx#L25) | M01, M02 | Cada StripCard usa mesma política de evento/sessão; título do grupo não grava. |
| [StripCard](../../src/features/meetingsHub/NowStrip.tsx#L57) | M01, M02 | Cada StripCard usa mesma política de evento/sessão; título do grupo não grava. |
| [OutlookOption](../../src/features/meetingsHub/OutlookOption.tsx#L16) | S05 | Checkbox/control de integração conserva consentimento e reconexão explícitos. |
| [OutlookStatus](../../src/features/meetingsHub/OutlookStatus.tsx#L8) | M09 | Sincronizar/configurar/reconectar conforme estado; não desconectar acidentalmente. |
| [ParticipantsSheet](../../src/features/meetingsHub/ParticipantsSheet.tsx#L17) | P02, S05 | Usar convidados como candidatos já grava contexto; copiar lista para clipboard é adaptação distinta. Modal preserva foco. |
| [PeekCalendarMatch](../../src/features/meetingsHub/PeekCalendarMatch.tsx#L16) | M07 | Candidato tem abrir/associar/rejeitar via revisão, sem vínculo implícito. |
| [Candidate](../../src/features/meetingsHub/PeekCalendarMatch.tsx#L136) | M07 | Candidato tem abrir/associar/rejeitar via revisão, sem vínculo implícito. |
| [PeekHead](../../src/features/meetingsHub/PeekHead.tsx#L16) | M08, M01 | Cabeçalho do peek resolve reunião e título; fechar é controle comum. |
| [MarkRow](../../src/features/meetingsHub/PeekMeetingState.tsx#L15) | M06 | Marcar útil/não útil/limpar pela mesma API; não derivar marca do resumo. |
| [ResultRows](../../src/features/meetingsHub/PeekResult.tsx#L26) | M06, T04 | Abrir transcrição/pessoas/configuração; resultado textual copiável. |
| [OutcomeText](../../src/features/meetingsHub/PeekResult.tsx#L174) | M06, T04 | Abrir transcrição/pessoas/configuração; resultado textual copiável. |
| [TextLines](../../src/features/meetingsHub/PeekSections.tsx#L18) | E01 | Texto de leitura conserva seleção/cópia, sem menu próprio. |
| [PresentRow](../../src/features/meetingsHub/PeekSections.tsx#L31) | P02 | Nomes mostrados permitem copiar; perfil só com vínculo real. |
| [ItemList](../../src/features/meetingsHub/PeekSections.tsx#L66) | F01, F02, F04 | Cada arquivo/referência/atividade usa sua identidade própria. |
| [PreparationRow](../../src/features/meetingsHub/PeekSections.tsx#L119) | F01, F02, F04 | Preparação agrega objetos que herdam menus individuais. |
| [PersonAvatar](../../src/features/meetingsHub/PersonAvatar.tsx#L10) | Z00, P02 | Foto sem menu de imagem; se dentro de pessoa, herda alvo da pessoa. |
| [PropGroup](../../src/features/meetingsHub/PropertySheet.tsx#L7) | Z00 | Primitiva de apresentação; o objeto/valor filho fornece contexto, texto continua copiável. |
| [Label](../../src/features/meetingsHub/PropertySheet.tsx#L25) | Z00 | Primitiva de apresentação; o objeto/valor filho fornece contexto, texto continua copiável. |
| [PropRow](../../src/features/meetingsHub/PropertySheet.tsx#L34) | Z00 | Primitiva de apresentação; o objeto/valor filho fornece contexto, texto continua copiável. |
| [PropDisclosure](../../src/features/meetingsHub/PropertySheet.tsx#L64) | Z00 | Primitiva de apresentação; o objeto/valor filho fornece contexto, texto continua copiável. |
| [PropAction](../../src/features/meetingsHub/PropertySheet.tsx#L110) | Z00 | Botão comum dispara ação só por escolha primária; objeto do chamador define contexto. |
| [PropDash](../../src/features/meetingsHub/PropertySheet.tsx#L132) | Z00 | Primitiva de apresentação; o objeto/valor filho fornece contexto, texto continua copiável. |
| [Radio](../../src/features/meetingsHub/RespondForm.tsx#L22) | S05 | Escolha de formulário; clique secundário não seleciona nem envia. |
| [RespondForm](../../src/features/meetingsHub/RespondForm.tsx#L58) | S05 | Campos/radios normais; sem envio por menu e sem escolha de resposta implícita. |
| [RespondReview](../../src/features/meetingsHub/RespondReview.tsx#L9) | S05, E01 | Texto da revisão pode ser copiado; somente botão Enviar mantém efeito externo. |
| [RespondSheet](../../src/features/meetingsHub/RespondSheet.tsx#L18) | S05 | Camada de composição/revisão/envio; abrir menu não envia nem fecha sheet. |
| [ResponseRow](../../src/features/meetingsHub/ResponseRow.tsx#L20) | M02 | Responder… abre fluxo atual; opções de aceite/recusa não pulam revisão. |
| [ReviewSheet](../../src/features/meetingsHub/ReviewSheet.tsx#L10) | H01, S05 | Cada reunião tem M01; fundo/grupo só contexto de revisão, sem ação em lote inexistente. |
| [SignalIcons](../../src/features/meetingsHub/SignalIcons.tsx#L54) | M06 | Sinais visuais usam a reunião associada e destino do indicador. |
| [SignalRows](../../src/features/meetingsHub/SignalIcons.tsx#L87) | M06 | Linhas informativas podem abrir destino real ou copiar estado. |
| [SpeakerLanes](../../src/features/meetingsHub/SpeakerLanes.tsx#L9) | T02, T05 | Nome/trecho abre voz/tempo; não iniciar playback quando apenas abre menu. |
| [SummaryBlock](../../src/features/meetingsHub/SummaryBlock.tsx#L22) | T04, E01 | Copiar/gerar/regenerar resumo; texto selecionado prevalece sobre o documento inteiro. |
| [SummaryMarkdown](../../src/features/meetingsHub/SummaryBlock.tsx#L111) | T04, E01 | Texto gerado: copiar seleção/resumo; sem interpretação como HTML executável. |
| [TabBar](../../src/features/meetingsHub/TabBar.tsx#L10) | Z00 | Abas continuam controles normais; não nova aba, duplicação ou fechamento de página. |
| [TimeGridView](../../src/features/meetingsHub/TimeGridView.tsx#L19) | M03, M04, M01, M02 | Horário vazio/data/fuso/evento têm alvos separados; rascunho de drag sem menu. |
| [Draft](../../src/features/meetingsHub/TimeGridView.tsx#L129) | Z00 | Prévia transitória do drag; nenhum menu ou persistência. |
| [ZoneHeadings](../../src/features/meetingsHub/TimeGutter.tsx#L21) | M04 | Copiar horário com fuso e abrir configuração de fusos; não alterar reunião. |
| [TimeGutter](../../src/features/meetingsHub/TimeGutter.tsx#L51) | M04 | Copiar horário com fuso e abrir configuração de fusos; não alterar reunião. |
| [ViewSwitcher](../../src/features/meetingsHub/ViewSwitcher.tsx#L11) | Z00 | Controle de modo e número de dias; sem segundo menu sobre o DayMenu. |
| [DayMenu](../../src/features/meetingsHub/ViewSwitcher.tsx#L66) | Z00 | Dropdown de dias mantém interação própria, sem menu recursivo. |

### src/features/notes

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [BacklinksPanel](../../src/features/notes/BacklinksPanel.tsx#L14) | W11 | Linha abre/copia nota de origem; painel vazio não tem menu próprio. |
| [ColoredNoteEditor](../../src/features/notes/ColoredNoteEditor.tsx#L7) | W13, E01 | Tiptap colorido: edição suportada e fonte bruta; sem reticências/overlay/link/tabela/imagem de domínio prontos. |
| [NoteActionsMenu](../../src/features/notes/NoteActionsMenu.tsx#L52) | W10, Z00 | Fonte de comandos de nota a compartilhar; não abrir outro menu dentro de row/toggle/fonte. |
| [Divider](../../src/features/notes/NoteActionsMenu.tsx#L252) | Z00 | Separador decorativo, sem foco/menu. |
| [Group](../../src/features/notes/NoteActionsMenu.tsx#L256) | Z00 | Agrupador interno do menu; sem outro menu. |
| [Row](../../src/features/notes/NoteActionsMenu.tsx#L260) | Z00 | Item do menu executa só ação escolhida; não abre menu recursivo. |
| [ToggleRow](../../src/features/notes/NoteActionsMenu.tsx#L285) | Z00 | Toggle dentro de menu conserva semântica checkbox, sem outro menu. |
| [FontPickerOption](../../src/features/notes/NoteActionsMenu.tsx#L324) | Z00 | Opção de fonte dentro do menu; sem menu recursivo. |
| [NoteEditor](../../src/features/notes/NoteEditor.tsx#L68) | E01, E02, E03, E04, E05, E06, E07, E08, E09, W10, W12, W13 | Ramo BlockNote usa UI da biblioteca e save Markdown lossy; ramo colorido retorna antes do frame/overlay e usa W13. Não assumir paridade de comandos nem persistência de propriedades ricas. |
| [EditorInner](../../src/features/notes/NoteEditor.tsx#L122) | E01, E02, E03, E04, E05, E06, E07, E08, E09, W10, W12, L01, L02, L03, L04, L05, L06, L07 | Ramo BlockNote usa UI da biblioteca e save Markdown lossy; ramo colorido retorna antes do frame/overlay e usa W13. Não assumir paridade de comandos nem persistência de propriedades ricas. |
| [NoteEditorFrame](../../src/features/notes/NoteEditorFrame.tsx#L18) | W10, E01 | Distinguir workspace/standalone/embedded; notas embutidas sem duplicar/excluir. |
| [NoteFileDiagnosticDetail](../../src/features/notes/NoteFileDiagnosticDetail.tsx#L5) | W12 | Copiar detalhe/caminho mostrado; sem conteúdo adicional não exibido. |
| [NoteFileSettingsLink](../../src/features/notes/NoteFileSettingsLink.tsx#L6) | W11, W12 | Abrir configuração de arquivo/reindexação; não inventar nova janela. |
| [NoteHeader](../../src/features/notes/NoteHeader.tsx#L16) | W10, W11 | Título resolve nota; tag copia/busca; data conserva seleção textual. |
| [NoteLoadingSkeleton](../../src/features/notes/NoteLoadingSkeleton.tsx#L3) | Z00 | Sem menu enquanto identidade/conteúdo não está pronto. |
| [NoteRecovery](../../src/features/notes/NoteRecovery.tsx#L8) | W12, E01 | Copiar buffer retido/retry e preservar reconciliação; textarea nativa. |
| [TrashUndoBar](../../src/features/notes/TrashUndoBar.tsx#L7) | W12 | Desfazer explícito usando undo vigente; não restaurar outra nota nem expirar no menu. |

### src/features/people

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [ImportPeopleSheet](../../src/features/people/ImportPeopleSheet.tsx#L15) | S05, P02 | Candidatos podem copiar nome; selecionar/importar com consentimento explícito existente. |
| [PeopleBrowser](../../src/features/people/PeopleBrowser.tsx#L34) | P01, Z00 | Menu em pessoa concreta; contêiner vazio/retry não inventa objeto. |
| [RowMeta](../../src/features/people/PeopleList.tsx#L27) | Z00 | Contagem/status herdam pessoa da linha. |
| [PeopleList](../../src/features/people/PeopleList.tsx#L42) | P01 | Linha de pessoa usa ID clicado; buscar/importar/adicionar são controles normais. |
| [PersonDetail](../../src/features/people/PersonDetail.tsx#L39) | P01, P04, P05, P06, M01 | Cabeçalho de pessoa, amostra, memória e reunião recente têm menus específicos. |
| [SampleRow](../../src/features/people/SampleRow.tsx#L24) | P04 | Ouvir, abrir origem, metadados e revogar pelo fluxo com motivo. |
| [VoiceMemory](../../src/features/people/VoiceMemory.tsx#L13) | P05 | Esquecer/voltar a lembrar/retry segundo estado; manter motivo e confirmação. |
| [PersonAvatar](../../src/features/people/personVisual.tsx#L21) | Z00, P01 | Avatar decorativo não tem Salvar imagem; herda pessoa quando houver contexto. |

### src/features/sessions

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [SessionNotes](../../src/features/sessions/SessionNotes.tsx#L10) | W10, E01 | Editor da sessão usa restrições de nota embutida e edição nativa. |

### src/features/settings

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [SliderControl](../../src/features/settings/AppearanceControls.tsx#L16) | S01 | Copiar/restaurar valor na linha; slider conserva teclado e foco. |
| [AccentPicker](../../src/features/settings/AppearanceControls.tsx#L80) | S01, E01 | Copiar nome/hex e restaurar tangerina; input hex nativo. |
| [AccentDetails](../../src/features/settings/AppearanceControls.tsx#L140) | S01 | Copiar informação de contraste/cor, sem menu no botão de amostra. |
| [AppearanceSection](../../src/features/settings/AppearanceSection.tsx#L48) | S01 | Cada uma das oito linhas de aparência mapeada na seção 4; preservar save atual. |
| [CalendarSection](../../src/features/settings/CalendarSection.tsx#L11) | S01, S03 | Fusos: copiar/subir/descer/remover; fuso local usa padrão do sistema. |
| [ChordCapture](../../src/features/settings/ChordCapture.tsx#L9) | S02 | Captura não deve consumir tecla Menu/Shift+F10 como atalho salvo sem intenção. |
| [DirectoryPhotosRow](../../src/features/settings/DirectoryPhotosRow.tsx#L18) | S01, S05 | Copiar estado; permissão do diretório só pelo fluxo explícito. |
| [IntegrationsSection](../../src/features/settings/IntegrationsSection.tsx#L9) | M09, S01 | Outlook e títulos delegam a linhas específicas, sem reset global. |
| [TitlesSection](../../src/features/settings/IntegrationsSection.tsx#L29) | M09, S01 | Outlook e títulos delegam a linhas específicas, sem reset global. |
| [DeviceSelect](../../src/features/settings/RecordingSection.tsx#L12) | S03 | Nome/default/atualizar na linha; opção aberta sem menu aninhado. |
| [RecordingSection](../../src/features/settings/RecordingSection.tsx#L56) | S03, S01 | Dispositivos copiam/atualizam; detecção e automação usam preferências canônicas. |
| [SettingsFilter](../../src/features/settings/SettingsFilter.tsx#L11) | G03, S01 | Input nativo; resultado abre linha; sem menu de opção sobre busca aberta. |
| [SettingsLayout](../../src/features/settings/SettingsLayout.tsx#L43) | S01, G02 | Página/linha resolvida; sidebar sem nova aba e busca conserva edição. |
| [SettingsRebuildError](../../src/features/settings/SettingsRebuildError.tsx#L6) | S04, S06 | Copiar erro/caminho e manter recuperação sugerida; nenhum reset de arquivos. |
| [DiagnosticsText](../../src/features/settings/SettingsSections.tsx#L21) | S04, E01 | Texto diagnóstico selecionável/copiável sem anexar conteúdo oculto. |
| [DiagnosticsSection](../../src/features/settings/SettingsSections.tsx#L32) | S04 | Diagnóstico mostrado pode ser copiado; nenhuma geração de dump extra implícita. |
| [SettingsView](../../src/features/settings/SettingsView.tsx#L47) | Z00, S06 | Composição e loading; erros de carregamento com retry/texto copiável. |
| [SystemChordRow](../../src/features/settings/ShortcutsSection.tsx#L43) | S02 | Por linha: alterar/restaurar/copiar; lista dos demais atalhos só consulta/cópia. |
| [ShortcutsSection](../../src/features/settings/ShortcutsSection.tsx#L177) | S02 | Por linha: alterar/restaurar/copiar; lista dos demais atalhos só consulta/cópia. |
| [StorageSection](../../src/features/settings/StorageSection.tsx#L46) | S04, E01 | Caminho nativo, cópia/reindexação pelo fluxo atual; abrir pasta é novo comando. |
| [TranscriptionSection](../../src/features/settings/TranscriptionSection.tsx#L27) | S01, S03 | Cada configuração conserva validador/persistência; modelos não instalam por menu aberto. |
| [SettingsSection](../../src/features/settings/controls.tsx#L10) | Z00 | Página/container; filhos resolvem preferências. |
| [SettingsGroup](../../src/features/settings/controls.tsx#L46) | Z00 | Agrupador; sem reset de grupo não especificado. |
| [SettingsCard](../../src/features/settings/controls.tsx#L64) | Z00 | Moldura visual sem menu. |
| [SettingsRow](../../src/features/settings/controls.tsx#L73) | S01 | Contexto de preferência na label/área não interativa, nunca sobrepor menu nativo do controle. |
| [Switch](../../src/features/settings/controls.tsx#L126) | S05 | Toggle normal, sem menu próprio e sem mudança por botão secundário. |
| [Segmented](../../src/features/settings/controls.tsx#L157) | S05 | Opções normais; sem menu contextual extra. |

### src/features/shell

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [CommandPalette](../../src/features/shell/CommandPalette.tsx#L42) | G03, G04 | Input nativo; resultado tipado herda menu do objeto; fechar menu não fecha paleta inteira. Resultado event/Outlook usa M02, sessão/gravação usa M01. |
| [PaletteList](../../src/features/shell/PaletteList.tsx#L32) | G04 | Nota/reunião/trecho/pessoa usam política de seu tipo; Marked é apenas destaque de texto. Resultado event/Outlook usa M02, sessão/gravação usa M01. |
| [Marked](../../src/features/shell/PaletteList.tsx#L81) | Z00 | Destaque textual, herda resultado e preserva seleção. |
| [PaletteOption](../../src/features/shell/PaletteList.tsx#L97) | G04 | Menu pelo tipo/ID do resultado; comandos não fingem ser notas deletáveis. Resultado event/Outlook usa M02, sessão/gravação usa M01. |
| [ShortcutList](../../src/features/shell/ShortcutList.tsx#L19) | S02 | Copiar combinação/nome; alterar só atalhos realmente configuráveis. |
| [ShortcutNotice](../../src/features/shell/ShortcutNotice.tsx#L9) | S06, S02 | Abrir configuração e copiar problema; não dispensar aviso ao abrir menu. |
| [ShortcutSheet](../../src/features/shell/ShortcutSheet.tsx#L12) | S05, S02 | Linhas de consulta podem copiar combinação; modal preserva foco. |
| [(módulo / render anônimo / controlador)](../../src/features/shell/usePaletteActions.tsx#L1) | Z00 | Registro de ações com ícones JSX, não um componente de superfície; reutilizar comandos por ID. |

### src/features/workspace

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [BoardTools](../../src/features/workspace/BoardTools.tsx#L12) | W01 | Toolbar mantém criação primária; menu do fundo usa coordenada do clique. |
| [ChecklistActions](../../src/features/workspace/ChecklistActions.tsx#L47) | W07 | Integração contextual é A: taskToActivity/linkedTask devem receber sourceItemId explícito; overlay existe no BlockNote normal, não no Tiptap colorido. |
| [ProgressSlider](../../src/features/workspace/ItemProps.tsx#L19) | W08 | Progresso da atividade, copiar/definir valor por comando; slider normal. |
| [ActivityProps](../../src/features/workspace/ItemProps.tsx#L66) | W02, W08, W05 | Progresso/área/dependências da atividade selecionada. |
| [NoteProps](../../src/features/workspace/ItemProps.tsx#L156) | W03, W08 | Promover nota/mostrar propriedades sem trocar identidade. |
| [OffBoardProps](../../src/features/workspace/ItemProps.tsx#L176) | W03 | Colocar nota no quadro, copiar/duplicar/lixeira conforme contexto; sem remover item inexistente. |
| [KindSwitch](../../src/features/workspace/KindSwitch.tsx#L8) | Z00 | Alternância nota/atividade continua controle explícito; conversão pode estar no menu do item. |
| [NotesDrawer](../../src/features/workspace/NotesDrawer.tsx#L42) | W06, G03 | Linha de nota/item com ID exato; pesquisa nativa, gaveta sem menu global. |
| [SideEditor](../../src/features/workspace/SideEditor.tsx#L20) | W08, W10, E01, W12 | Cabeçalho, conteúdo, reunião de origem e falha têm contextos distintos. |
| [NoteBody](../../src/features/workspace/SideEditor.tsx#L167) | W10, E01, W12 | Nota real e erro com buffer; versão embedded preserva restrições. |
| [WorkspaceRoute](../../src/features/workspace/WorkspaceRoute.tsx#L21) | W01, W02, W03, W04, W05, W12 | Orquestra alvos do quadro; recuperação/retry seguem fluxo atual. |
| [WorkspaceToolbar](../../src/features/workspace/WorkspaceToolbar.tsx#L11) | W12, W01 | Save/retry/exportação de recuperação mantidos; recarregar salvo preserva confirmação. |

### src/lib

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [AppError](../../src/lib/AppError.tsx#L8) | S06 | Copiar mensagem/build/sessão/log, retry e navegação existentes; sem reload destrutivo oculto. |
| [DesktopLifecycle](../../src/lib/DesktopLifecycle.tsx#L13) | S06, Z00 | Orquestra salvamento/saída; aviso copiável e retry, sem menu próprio que force exit. |
| [DesktopRecoveryDialog](../../src/lib/DesktopRecoveryDialog.tsx#L15) | S06, S05 | Manter aberto/tentar de novo/descartar continuam escolhas explícitas do diálogo. |

### src/routes

| Componente / origem | Menus | Comportamento recomendado |
| --- | --- | --- |
| [NoteDetailError](../../src/routes/NoteDetailRoute.tsx#L14) | W12, S06 | Falha de nota oferece retry/outro destino/diagnóstico; sem menu de nota não carregada. |
| [PeopleRoute](../../src/routes/PeopleRoute.tsx#L15) | Z00 | Composição do diretório; menus pertencem a pessoa/amostra. |
| [SettingsRoute](../../src/routes/SettingsRoute.tsx#L6) | Z00 | Composição das nove páginas; menus pertencem a linhas/controles. |
| [RootLayout](../../src/routes/__root.tsx#L30) | Z00, S06, N04 | Shell e controladores delegam aos filhos; falha inicial com retry/cópia. Resolvedor raiz decide menu de domínio, nativo preservado ou supressão de menu WebView. |

## 9. Evidência de cobertura e limites

- Inventário estrutural: 173 arquivos TSX e 259 componentes nomeados, mais sete módulos sem componente nomeado, todos classificados. Isso não mede correção semântica de cada recomendação.
- Superfícies adicionais explícitas: nove famílias de UI de bibliotecas; cinco superfícies nativas/WebView; 14 rotas distintas; nove páginas e 38 linhas de configuração; 14 tipos BlockNote e um bloco meeting de demonstração, fora do escopo funcional.
- Exclusões de teste/harness estão enumeradas no JSON. A validação usa essa lista exata, não um filtro que esconderia qualquer futuro diretório chamado test. Os imports alcançam os módulos, mas não provam que todo ramo ou fixture é produto utilizável.
- Hashes de fontes de produto, lógica auxiliar de mouse/voz e versões/fontes de dependências registram esta fotografia. O auditor é uma ferramenta de auditoria pontual, não teste de produto nem gate de CI: editar uma fonte exige decidir conscientemente se o mapa deve ser atualizado.
- O auditor verifica conjuntos/AST/hashes/IDs/links, cruza rotas com createRoute, configurações com SETTINGS_ROWS e blocos com defaultBlockSpecs. Não verifica se uma ação E existe, se A é simples, se Z00 é adequado ou se um menu nativo realmente funciona. A saída chama isso structuralStatus; não declara 100% funcional.
- [Inventário verificável em JSON](2026-11-08-context-menu-inventory.json) e [revisão independente original](2026-11-08-context-menu-opus-review.md).
- Validação: `node tools/audits/context-menu-map.mjs`. A contagem de ausências é calculada, não um zero fixo. Fonte e comportamento do WebView/BlockNote foram lidos; gestos reais de botão direito em Tauri continuam como aceite da implementação, não foram executados nesta entrega documental.
- Experimento isolado do serializer BlockNote: parágrafo centralizado/colorido reabriu alinhado à esquerda e sem cor; legenda de imagem reabriu como parágrafo separado, caption vazia. Não houve acesso a notas reais nem alteração de dados/app/launcher.

## 10. Resultado da validação independente

Opus 5.5 Personal revisou o head `52e8f61`, confirmou a contagem estática por análise independente e encontrou 14 problemas. O autor conferiu os achados e corrigiu o mapa/inventário/auditor. A revisão amostrou recomendações de maior risco; não leu as 259 linhas individualmente. Não houve uma segunda revisão independente do documento corrigido.

| Achado | Tratamento nesta revisão |
| --- | --- |
| 1 · menu WebView ausente | N04 e resolvedor raiz seletivo; cinco superfícies nativas explícitas |
| 2 · identificação aprende voz | T02/P03 explicam criação de pessoa, memória e confirmação pelo fluxo existente |
| 3 · meeting fixture | E09 e componentes classificados como demonstração, sem ações funcionais |
| 4 · UI BlockNote e save lossy | L01–L07, reclassificação E/A e restrições de persistência, com experimento isolado |
| 5 · nota colorida | W13 e inventário por ramo, sem paridade falsa de menu/checklist/link |
| 6 · comandos presos à seleção | W02/W07 e registro exigem item/source IDs explícitos |
| 7 · portal em sheet modal | Regra de Dialog/DismissableLayer e critério de foco/ponteiro |
| 8 · remoção de cartão apaga arestas | W02 exige itemId e undo de arestas; preserva nota e outros cartões |
| 9 · seek não é ouvir | T01 separa posicionar E de reproduzir A |
| 10 · notificações sem ações | N02 não promete clique/abrir; fontes auto_record e call_detector registradas |
| 11 · busca por evento | G04 discrimina M02 e M01 |
| 12 · resposta Outlook | M02 preserva ocorrência/série/notify/revisão, inclusive notify=false |
| 13 · teclado e Ctrl+clique | Equivalente focável para fundos e guarda secundária macOS |
| 14 · menus redundantes em rotas | Rotas guardam destino/explicação; menus definidos por alvo, sem união incompleta |

### Verificações das correções

O auditor corrigido passou. Em cópia isolada do inventário, cinco controles negativos também passaram: remover política de configuração, rota, superfície de biblioteca, bloco de editor ou política de componente fez a validação falhar como esperado; a cópia íntegra passou. Esses testes validam o auditor, não os menus futuros. A derivação de `createRoute` produziu 14 caminhos únicos normalizados; declarações de layout e índice que apontam para o mesmo caminho contam uma vez. Isso substitui a contagem manual de 15 mencionada no relatório original.
