/** @import { Rule } from 'eslint' */
/** @import * as ESTree from 'estree' */

const EXITS = new Set(['ReturnStatement', 'ThrowStatement', 'ContinueStatement', 'BreakStatement']);

/** @type {Rule.RuleModule} */
const earlyExit = {
  meta: {
    type: 'suggestion',
    docs: { description: 'Require an early exit over an `if` wrapping the remainder of a function or loop body' },
    messages: {
      earlyExit: 'Exit early with `if (...) {{exit}};` rather than wrapping the remainder of the body in an `if`.'
    },
    schema: []
  },
  create(context) {
    /**
     * @param {ESTree.Node} body
     * @param {'return' | 'continue'} exit
     */
    function check(body, exit) {
      if (body.type !== 'BlockStatement') return;
      const last = body.body.at(-1);

      if (last?.type !== 'IfStatement' || last.alternate) return;
      if (isStandaloneExit(last.consequent)) return;
      context.report({ node: last, messageId: 'earlyExit', data: { exit } });
    }

    /** @param {ESTree.Function} node */
    const checkFunctionBody = (node) => check(node.body, 'return');
    /** @param {ESTree.ForStatement | ESTree.ForInStatement | ESTree.ForOfStatement | ESTree.WhileStatement | ESTree.DoWhileStatement} node */
    const checkLoopBody = (node) => check(node.body, 'continue');

    return {
      FunctionDeclaration: checkFunctionBody,
      FunctionExpression: checkFunctionBody,
      ArrowFunctionExpression: checkFunctionBody,
      ForStatement: checkLoopBody,
      ForInStatement: checkLoopBody,
      ForOfStatement: checkLoopBody,
      WhileStatement: checkLoopBody,
      DoWhileStatement: checkLoopBody
    };
  }
};

/** @param {ESTree.Statement} statement */
function isStandaloneExit(statement) {
  if (statement.type !== 'BlockStatement') return EXITS.has(statement.type);

  return statement.body.length === 0 || (statement.body.length === 1 && EXITS.has(statement.body[0].type));
}

export default earlyExit;
